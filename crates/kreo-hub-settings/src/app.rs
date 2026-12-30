//! The settings app component.

use kreo_hub_core::Section;
use relm4::{Component, ComponentParts, ComponentSender, adw};
use tokio::sync::mpsc;

use crate::backend::{self, Event, Job};
use crate::convert;
use crate::window::Widgets;

/// A message from a widget. The values are widget values.
#[derive(Debug)]
pub(crate) enum AppMsg {
    /// Apply in "Keyboard lighting" with the combo position.
    ApplyLighting(u32),
    /// Apply in "Music lighting" with the spin values.
    ApplyMusic { gain: f64, smoothness: f64 },
    /// A Hub editor button.
    OpenEditor(Section),
}

/// The app model.
pub(crate) struct App {
    jobs: mpsc::UnboundedSender<Job>,
    state: Option<String>,
    error: Option<String>,
}

impl Component for App {
    type CommandOutput = Event;
    type Input = AppMsg;
    type Output = ();
    type Init = ();
    type Root = adw::ApplicationWindow;
    type Widgets = Widgets;

    fn init_root() -> Self::Root {
        adw::ApplicationWindow::builder()
            .title("Kreo KB Hub Settings")
            .default_width(480)
            .default_height(720)
            .width_request(360)
            .height_request(400)
            .build()
    }

    fn init(_: (), root: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let widgets = Widgets::build(&root, sender.input_sender());
        let (jobs, receiver) = mpsc::unbounded_channel();
        sender.command(move |out, shutdown| {
            shutdown
                .register(backend::run(receiver, move |event| out.emit(event)))
                .drop_on_shutdown()
        });
        widgets.set_online(false);
        let model = Self {
            jobs,
            state: None,
            error: None,
        };
        ComponentParts { model, widgets }
    }

    fn update_with_view(
        &mut self,
        _: &mut Self::Widgets,
        message: Self::Input,
        _: ComponentSender<Self>,
        _: &Self::Root,
    ) {
        match message {
            AppMsg::ApplyLighting(position) => {
                if let Some(index) = convert::lighting_to_wire(position) {
                    self.send(Job::SetLighting(index));
                }
            }
            AppMsg::ApplyMusic { gain, smoothness } => self.send(Job::SetMusic {
                gain: convert::gain_to_wire(gain),
                smoothness: convert::smoothness_to_wire(smoothness),
            }),
            AppMsg::OpenEditor(section) => self.send(Job::OpenEditor(section)),
        }
    }

    fn update_cmd_with_view(
        &mut self,
        widgets: &mut Self::Widgets,
        message: Self::CommandOutput,
        _: ComponentSender<Self>,
        _: &Self::Root,
    ) {
        match message {
            Event::Online(snapshot) => {
                widgets.show_settings(&snapshot.settings);
                self.state = Some(snapshot.state);
                widgets.set_online(true);
            }
            Event::Settings(settings) => widgets.show_settings(&settings),
            Event::State(state) => self.state = Some(state),
            Event::Offline => {
                self.state = None;
                widgets.set_online(false);
            }
            Event::Failed(text) => self.error = Some(text),
        }
        widgets.set_status(&convert::status_line(
            self.state.as_deref(),
            self.error.as_deref(),
        ));
    }
}

impl App {
    fn send(&self, job: Job) {
        // The D-Bus task ends only when the app shuts down, so a failed send has nobody to tell.
        let _ = self.jobs.send(job);
    }
}
