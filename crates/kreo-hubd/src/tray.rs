//! The StatusNotifierItem of the daemon. It follows the Tray section of `docs/spec/ui.md`.

use std::process;

use kreo_hub_core::{Command, LightingPreset, Mode, Section, Settings, State};
use ksni::menu::{RadioGroup, RadioItem, StandardItem, Submenu};
use ksni::{Category, MenuItem, ToolTip, Tray, TrayMethods};

use crate::message::Commands;

const APP_ID: &str = "dev.upayan.KreoHub";
const TITLE: &str = "Kreo KB Hub";
const SETTINGS_APP: &str = "kreo-hub-settings";

/// Stops the Hub and exits 0.
pub(crate) type Quit = Box<dyn Fn() + Send>;

/// The tray icon and its menu.
pub(crate) struct KreoTray {
    settings: Settings,
    state: State,
    commands: Commands,
    quit: Quit,
}

impl KreoTray {
    pub(crate) fn new(settings: Settings, commands: Commands, quit: Quit) -> Self {
        Self {
            settings,
            state: State::Starting,
            commands,
            quit,
        }
    }

    /// Shows the saved settings. The daemon calls it on every `SettingsChanged`.
    pub(crate) fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
    }

    /// Shows the `State` property in the tooltip.
    pub(crate) fn set_state(&mut self, state: State) {
        self.state = state;
    }

    /// Runs a command on the controller thread. Menu callbacks must not block, so the command
    /// runs on its own task.
    fn send(&self, command: Command) {
        let commands = self.commands.clone();
        tokio::spawn(async move {
            if let Err(error) = commands.run(command).await {
                let text = zbus::DBusError::description(&error).unwrap_or("unknown error");
                tracing::warn!("The Kreo tray action failed: {text}");
            }
        });
    }
}

impl Tray for KreoTray {
    fn id(&self) -> String {
        APP_ID.to_owned()
    }

    fn category(&self) -> Category {
        Category::Hardware
    }

    fn title(&self) -> String {
        TITLE.to_owned()
    }

    fn icon_name(&self) -> String {
        APP_ID.to_owned()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: tooltip(self.state),
            ..ToolTip::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        menu(&self.settings)
    }

    fn tray_unavailable(&self, reason: ksni::Error) -> bool {
        tracing::warn!("Kreo found no tray host: {reason}. The icon shows when a host starts.");
        true
    }
}

/// Starts the tray service. Returns None when the session bus refuses it. The daemon then runs
/// without a tray.
pub(crate) async fn spawn(tray: KreoTray) -> Option<ksni::Handle<KreoTray>> {
    match tray.assume_sni_available(true).spawn().await {
        Ok(handle) => Some(handle),
        Err(error) => {
            tracing::warn!("Kreo could not show its tray icon: {error}");
            None
        }
    }
}

fn tooltip(state: State) -> String {
    format!("{TITLE}: {state}")
}

/// The menu for the saved settings.
fn menu(settings: &Settings) -> Vec<MenuItem<KreoTray>> {
    vec![
        action("Show Kreo KB Hub", |tray| tray.send(Command::ShowHub)),
        submenu("Lighting", vec![lighting(settings)]),
        submenu(
            "Music",
            vec![
                action("Use music lighting", |tray| {
                    let settings = &tray.settings;
                    tray.send(Command::SetMusic(settings.gain, settings.smoothness));
                }),
                action("Change music effect in the Hub", |tray| {
                    tray.send(Command::OpenEditor(Section::Audio));
                }),
            ],
        ),
        submenu(
            "Editors",
            Section::ALL
                .into_iter()
                .map(|section| {
                    action(editor_label(section), move |tray| {
                        tray.send(Command::OpenEditor(section));
                    })
                })
                .collect(),
        ),
        action("Settings…", |_| open_settings()),
        action("Quit", |tray| (tray.quit)()),
    ]
}

/// The 17 lighting presets. The saved preset is checked while the mode is Lighting.
fn lighting(settings: &Settings) -> MenuItem<KreoTray> {
    let selected = settings
        .lighting
        .filter(|_| settings.mode == Mode::Lighting)
        .map_or(usize::MAX, |preset| usize::from(preset.index()));
    RadioGroup {
        selected,
        select: Box::new(|tray: &mut KreoTray, index, _| {
            if let Some(preset) = u8::try_from(index).ok().and_then(LightingPreset::new) {
                tray.send(Command::SetLighting(preset));
            }
        }),
        options: LightingPreset::all()
            .map(|preset| RadioItem {
                label: preset.hub_name().to_owned(),
                ..RadioItem::default()
            })
            .collect(),
    }
    .into()
}

fn editor_label(section: Section) -> &'static str {
    match section {
        Section::Device => "Device",
        Section::Keys => "Keys",
        Section::Lighting => "Lighting",
        Section::Audio => "Audio",
        Section::Macros => "Macros",
    }
}

fn action(label: &str, activate: impl Fn(&mut KreoTray) + Send + 'static) -> MenuItem<KreoTray> {
    StandardItem {
        label: label.to_owned(),
        activate: Box::new(move |tray: &mut KreoTray, _| activate(tray)),
        ..StandardItem::default()
    }
    .into()
}

fn submenu(label: &str, items: Vec<MenuItem<KreoTray>>) -> MenuItem<KreoTray> {
    Submenu {
        label: label.to_owned(),
        submenu: items,
        ..Submenu::default()
    }
    .into()
}

/// Starts the settings app and reaps it when it exits.
fn open_settings() {
    match process::Command::new(SETTINGS_APP).spawn() {
        Ok(mut child) => {
            tokio::task::spawn_blocking(move || child.wait());
        }
        Err(error) => tracing::warn!("Kreo could not start {SETTINGS_APP}: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, mpsc};

    use kreo_hub_core::{Gain, Smoothness};
    use rstest::rstest;

    use super::*;
    use crate::message::Message;

    fn label(item: &MenuItem<KreoTray>) -> &str {
        match item {
            MenuItem::Standard(item) => &item.label,
            MenuItem::Submenu(item) => &item.label,
            MenuItem::Checkmark(item) => &item.label,
            MenuItem::RadioGroup(_) => "<radio group>",
            MenuItem::Separator => "<separator>",
        }
    }

    fn labels(items: &[MenuItem<KreoTray>]) -> Vec<&str> {
        items.iter().map(label).collect()
    }

    fn submenu_items<'a>(items: &'a [MenuItem<KreoTray>], name: &str) -> &'a [MenuItem<KreoTray>] {
        items
            .iter()
            .find_map(|item| match item {
                MenuItem::Submenu(item) if item.label == name => Some(item.submenu.as_slice()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no {name} submenu"))
    }

    fn radio_group(items: &[MenuItem<KreoTray>]) -> &RadioGroup<KreoTray> {
        match submenu_items(items, "Lighting") {
            [MenuItem::RadioGroup(group)] => group,
            other => panic!("the Lighting submenu holds {} items", other.len()),
        }
    }

    fn settings(mode: Mode, lighting: Option<u8>) -> Settings {
        Settings {
            mode,
            lighting: lighting.and_then(LightingPreset::new),
            ..Settings::default()
        }
    }

    #[test]
    fn top_level_items() {
        let items = menu(&Settings::default());
        assert_eq!(
            labels(&items),
            [
                "Show Kreo KB Hub",
                "Lighting",
                "Music",
                "Editors",
                "Settings…",
                "Quit"
            ]
        );
    }

    #[test]
    fn lighting_has_one_radio_item_per_preset() {
        let items = menu(&Settings::default());
        let group = radio_group(&items);
        assert_eq!(group.options.len(), 17);
        let names: Vec<_> = group
            .options
            .iter()
            .map(|item| item.label.as_str())
            .collect();
        let expected: Vec<_> = LightingPreset::all()
            .map(LightingPreset::hub_name)
            .collect();
        assert_eq!(names, expected);
        assert_eq!(names[0], "Static");
        assert_eq!(names[16], "Off");
    }

    #[test]
    fn music_has_no_effect_picker() {
        let items = menu(&Settings::default());
        assert_eq!(
            labels(submenu_items(&items, "Music")),
            ["Use music lighting", "Change music effect in the Hub"]
        );
    }

    #[test]
    fn editors_list_every_section() {
        let items = menu(&Settings::default());
        assert_eq!(
            labels(submenu_items(&items, "Editors")),
            ["Device", "Keys", "Lighting", "Audio", "Macros"]
        );
    }

    #[rstest]
    #[case::lighting(settings(Mode::Lighting, Some(3)), Some(3))]
    #[case::first(settings(Mode::Lighting, Some(0)), Some(0))]
    #[case::last(settings(Mode::Lighting, Some(16)), Some(16))]
    #[case::no_preset(settings(Mode::Lighting, None), None)]
    #[case::music(settings(Mode::Music, Some(5)), None)]
    #[case::hub(settings(Mode::Hub, Some(5)), None)]
    fn checked_radio_item(#[case] settings: Settings, #[case] checked: Option<usize>) {
        let items = menu(&settings);
        let group = radio_group(&items);
        let checked_now = (0..group.options.len()).find(|index| *index == group.selected);
        assert_eq!(checked_now, checked);
    }

    #[rstest]
    #[case(State::Starting, "Kreo KB Hub: starting")]
    #[case(State::WaitingForDevice, "Kreo KB Hub: waiting-for-device")]
    #[case(State::Ready, "Kreo KB Hub: ready")]
    fn tooltip_shows_the_state(#[case] state: State, #[case] text: &str) {
        assert_eq!(tooltip(state), text);
    }

    /// A tray whose commands land on `receiver`. `quit` reports whether Quit ran.
    fn tray(settings: Settings) -> (KreoTray, mpsc::Receiver<Message>, Arc<AtomicBool>) {
        let (sender, receiver) = mpsc::sync_channel(1);
        let quit = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&quit);
        let quit_fn: Quit = Box::new(move || flag.store(true, Ordering::SeqCst));
        let tray = KreoTray::new(settings, Commands::new(sender), quit_fn);
        (tray, receiver, quit)
    }

    /// Waits for the next command and answers it.
    async fn next_command(receiver: mpsc::Receiver<Message>) -> Command {
        let message = tokio::task::spawn_blocking(move || receiver.recv())
            .await
            .unwrap()
            .unwrap();
        match message {
            Message::Command(command, reply) => {
                let _ = reply.send(Ok(()));
                command
            }
            other => panic!("unexpected message {other:?}"),
        }
    }

    fn activate(tray: &mut KreoTray, path: &[&str]) {
        let items = tray.menu();
        let mut level = items.as_slice();
        let (last, parents) = path.split_last().unwrap();
        for parent in parents {
            level = submenu_items(level, parent);
        }
        let item = level
            .iter()
            .find_map(|item| match item {
                MenuItem::Standard(item) if item.label == *last => Some(item),
                _ => None,
            })
            .unwrap();
        (item.activate)(tray, None);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn music_lighting_sends_the_saved_tuning() {
        let saved = Settings {
            gain: Gain::new(15).unwrap(),
            smoothness: Smoothness::new(4).unwrap(),
            ..Settings::default()
        };
        let (mut tray, receiver, _) = tray(saved.clone());
        activate(&mut tray, &["Music", "Use music lighting"]);
        assert_eq!(
            next_command(receiver).await,
            Command::SetMusic(saved.gain, saved.smoothness)
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn music_effect_opens_the_audio_editor() {
        let (mut tray, receiver, _) = tray(Settings::default());
        activate(&mut tray, &["Music", "Change music effect in the Hub"]);
        assert_eq!(
            next_command(receiver).await,
            Command::OpenEditor(Section::Audio)
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn editor_items_open_their_section() {
        let (mut tray, receiver, _) = tray(Settings::default());
        activate(&mut tray, &["Editors", "Macros"]);
        assert_eq!(
            next_command(receiver).await,
            Command::OpenEditor(Section::Macros)
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn show_sends_show_hub() {
        let (mut tray, receiver, _) = tray(Settings::default());
        activate(&mut tray, &["Show Kreo KB Hub"]);
        assert_eq!(next_command(receiver).await, Command::ShowHub);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn radio_item_sends_its_preset() {
        let (mut tray, receiver, _) = tray(Settings::default());
        let items = tray.menu();
        let group = radio_group(&items);
        (group.select)(&mut tray, 4, None);
        assert_eq!(
            next_command(receiver).await,
            Command::SetLighting(LightingPreset::new(4).unwrap())
        );
    }

    #[test]
    fn quit_runs_the_quit_action() {
        let (mut tray, _receiver, quit) = tray(Settings::default());
        activate(&mut tray, &["Quit"]);
        assert!(quit.load(Ordering::SeqCst));
    }

    #[test]
    fn settings_follow_settings_changed() {
        let (mut tray, _receiver, _) = tray(Settings::default());
        tray.set_settings(settings(Mode::Lighting, Some(7)));
        assert_eq!(radio_group(&tray.menu()).selected, 7);
    }
}
