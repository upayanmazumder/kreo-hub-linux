//! The window layout: a banner, three groups and the status line.

use kreo_hub_core::{Section, Settings};
use relm4::adw::prelude::*;
use relm4::{Sender, adw, gtk};

use crate::app::AppMsg;
use crate::convert::{self, GAIN_RANGE, SMOOTHNESS_RANGE, SpinRange};

/// The text of the banner when the daemon is not on the bus.
pub(crate) const ABSENT_TEXT: &str = "kreo-hubd is not running.";

/// The widgets that the app changes after startup.
pub(crate) struct Widgets {
    banner: adw::Banner,
    controls: [adw::PreferencesGroup; 3],
    lighting: adw::ComboRow,
    effect: adw::ActionRow,
    gain: adw::SpinRow,
    smoothness: adw::SpinRow,
    status: gtk::Label,
}

impl Widgets {
    /// Builds the layout inside the window.
    pub(crate) fn build(window: &adw::ApplicationWindow, sender: &Sender<AppMsg>) -> Self {
        let banner = adw::Banner::builder().title(ABSENT_TEXT).build();

        let (lighting_group, lighting) = lighting_group(sender);
        let music = music_group(sender);
        let editors = editors_group(sender);

        let status = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .selectable(true)
            .css_classes(["dim-label"])
            .label(convert::status_line(None, None))
            .build();
        let status_group = adw::PreferencesGroup::new();
        status_group.add(&status);

        let page = adw::PreferencesPage::new();
        page.add(&lighting_group);
        page.add(&music.group);
        page.add(&editors);
        page.add(&status_group);

        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::new());
        view.add_top_bar(&banner);
        view.set_content(Some(&page));
        window.set_content(Some(&view));

        Self {
            banner,
            controls: [lighting_group, music.group, editors],
            lighting,
            effect: music.effect,
            gain: music.gain,
            smoothness: music.smoothness,
            status,
        }
    }

    /// Shows the saved settings.
    pub(crate) fn show_settings(&self, settings: &Settings) {
        self.lighting
            .set_selected(convert::lighting_position(settings.lighting));
        self.effect
            .set_subtitle(convert::music_effect_name(settings.music));
        self.gain.set_value(convert::gain_to_spin(settings.gain));
        self.smoothness
            .set_value(convert::smoothness_to_spin(settings.smoothness));
    }

    /// Shows or hides the banner and locks the controls while the daemon is not on the bus.
    pub(crate) fn set_online(&self, online: bool) {
        self.banner.set_revealed(!online);
        for group in &self.controls {
            group.set_sensitive(online);
        }
    }

    /// Replaces the status line.
    pub(crate) fn set_status(&self, text: &str) {
        self.status.set_label(text);
    }
}

/// The "Keyboard lighting" group and its preset combo.
fn lighting_group(sender: &Sender<AppMsg>) -> (adw::PreferencesGroup, adw::ComboRow) {
    let names = convert::lighting_names();
    let model = gtk::StringList::new(&names);
    let combo = adw::ComboRow::builder()
        .title("Preset")
        .model(&model)
        .selected(convert::NO_POSITION)
        .build();

    let apply = apply_button();
    apply.set_sensitive(false);
    let button = apply.clone();
    combo.connect_selected_notify(move |combo| {
        button.set_sensitive(convert::lighting_to_wire(combo.selected()).is_some());
    });
    let send = sender.clone();
    let row = combo.clone();
    apply.connect_clicked(move |_| send.emit(AppMsg::ApplyLighting(row.selected())));

    let group = adw::PreferencesGroup::builder()
        .title("Keyboard lighting")
        .build();
    group.set_header_suffix(Some(&apply));
    group.add(&combo);
    (group, combo)
}

/// The "Music lighting" group and the rows that show the saved values.
struct MusicGroup {
    group: adw::PreferencesGroup,
    effect: adw::ActionRow,
    gain: adw::SpinRow,
    smoothness: adw::SpinRow,
}

fn music_group(sender: &Sender<AppMsg>) -> MusicGroup {
    let change = gtk::Button::builder()
        .label("Change music effect in the Hub")
        .valign(gtk::Align::Center)
        .build();
    let send = sender.clone();
    change.connect_clicked(move |_| send.emit(AppMsg::OpenEditor(Section::Audio)));
    let effect = adw::ActionRow::builder()
        .title("Music effect")
        .subtitle(convert::music_effect_name(None))
        .build();
    effect.add_suffix(&change);

    let gain = spin_row("Gain", &GAIN_RANGE);
    let smoothness = spin_row("Smoothness", &SMOOTHNESS_RANGE);

    let apply = apply_button();
    let send = sender.clone();
    let (gain_row, smoothness_row) = (gain.clone(), smoothness.clone());
    apply.connect_clicked(move |_| {
        send.emit(AppMsg::ApplyMusic {
            gain: gain_row.value(),
            smoothness: smoothness_row.value(),
        });
    });

    let group = adw::PreferencesGroup::builder()
        .title("Music lighting")
        .description("The keyboard reacts to playback with its stored music effect.")
        .build();
    group.set_header_suffix(Some(&apply));
    group.add(&effect);
    group.add(&gain);
    group.add(&smoothness);
    MusicGroup {
        group,
        effect,
        gain,
        smoothness,
    }
}

/// The "Hub editors" group with one button per section.
fn editors_group(sender: &Sender<AppMsg>) -> adw::PreferencesGroup {
    let buttons = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .homogeneous(true)
        .min_children_per_line(1)
        .max_children_per_line(5)
        .column_spacing(6)
        .row_spacing(6)
        .build();
    for section in Section::ALL {
        let button = gtk::Button::with_label(convert::section_label(section));
        let send = sender.clone();
        button.connect_clicked(move |_| send.emit(AppMsg::OpenEditor(section)));
        buttons.append(&button);
    }
    let group = adw::PreferencesGroup::builder()
        .title("Hub editors")
        .description("Open a page of Kreo KB Hub.")
        .build();
    group.add(&buttons);
    group
}

fn apply_button() -> gtk::Button {
    gtk::Button::builder()
        .label("Apply")
        .valign(gtk::Align::Center)
        .css_classes(["suggested-action"])
        .build()
}

fn spin_row(title: &str, range: &SpinRange) -> adw::SpinRow {
    let row = adw::SpinRow::with_range(range.min, range.max, range.step);
    row.set_title(title);
    row.set_digits(range.digits);
    row
}
