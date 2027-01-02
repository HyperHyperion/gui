// SPDX-License-Identifier: AGPL-3.0-only
//! The screen that opens first.

use crate::file_field::FileField;
use crate::host::Host;
use crate::icon;
use crate::new_machine::{Answer, NewMachine};
use crate::parts::{self, Look};
use crate::theme::{Font, Theme};
use egui::{
    Align, CentralPanel, Frame, Layout, Margin, Panel, Rect, RichText, ScrollArea, Ui, vec2,
};

/// The thing that the user wants to open.
pub enum Choice {
    /// Starts a machine from the configuration file with this path.
    Start(String),
    /// Makes a new machine and starts it.
    Make {
        /// The path of the configuration file.
        path: String,
        /// The configuration.
        text: String,
    },
    /// Connects to an emulator that runs.
    Connect {
        /// The host and the port.
        address: String,
        /// The token of the port.
        token: Option<String>,
    },
}

/// The screen that opens first.
pub struct Start {
    configuration: FileField,
    address: String,
    token: String,
    /// The form for a new machine, if it is open.
    form: Option<NewMachine>,
}

impl Default for Start {
    fn default() -> Self {
        Self {
            configuration: FileField::default(),
            address: "localhost:4000".into(),
            token: String::new(),
            form: None,
        }
    }
}

impl Start {
    /// Shows the screen. The result is the thing that the user opened now.
    ///
    /// - `ui`: the window.
    /// - `host`: the computer or the browser.
    /// - `error`: the reason why the last choice was not successful.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        host: &mut dyn Host,
        error: Option<&str>,
    ) -> Option<Choice> {
        if let Some(form) = &mut self.form {
            return match form.show(ui, host, error)? {
                Answer::Make { path, text } => Some(Choice::Make { path, text }),
                Answer::Cancel => {
                    self.form = None;
                    ui.ctx().request_repaint();
                    None
                }
            };
        }
        let theme = Theme::of(ui);
        Panel::top("banner").exact_size(192.0).frame(Frame::new().fill(theme.background)).show(
            ui,
            |ui| {
                // The stripes look like the paper of a line printer.
                let rect = ui.max_rect();
                for stripe in [0.0, 2.0] {
                    let top = rect.min + vec2(0.0, stripe * 48.0);
                    ui.painter().rect_filled(
                        Rect::from_min_size(top, vec2(rect.width(), 48.0)),
                        0.0,
                        theme.surface,
                    );
                }
                ui.horizontal_centered(|ui| {
                    ui.add_space(72.0);
                    icon::logo(ui, 60.0, ui.visuals().dark_mode);
                    ui.label(RichText::new("HyperHyperion").font(Font::Heading.size(36.0)));
                });
            },
        );
        let frame = Frame::new().fill(theme.background).inner_margin(Margin::symmetric(72, 28));
        CentralPanel::default()
            .frame(frame)
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        if let Some(error) = error {
                            ui.label(parts::bold(error, 15.0).color(theme.error));
                        }
                        let abilities = host.abilities();
                        let mut choice = None;
                        if abilities.start_emulator {
                            choice = self.show_machines(ui, host);
                            ui.add_space(20.0);
                        }
                        if abilities.connect {
                            choice = choice.or(self.show_connection(ui));
                        }
                        choice
                    })
                    .inner
            })
            .inner
    }

    /// Shows the machines that the user opened before, and the field for a different one.
    ///
    /// - `ui`: the screen.
    /// - `host`: the computer.
    fn show_machines(&mut self, ui: &mut Ui, host: &mut dyn Host) -> Option<Choice> {
        let muted = Theme::of(ui).muted;
        let mut choice = None;
        ui.label(parts::bold("Start a machine", 20.0));
        for machine in host.machines() {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(parts::bold(&machine.name, 17.0));
                    ui.label(RichText::new(&machine.path).monospace().color(muted));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let button = parts::button(ui, "Start", Look::Main);
                    let name = format!("Start {}", machine.name);
                    button
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                    if button.clicked() {
                        choice = Some(Choice::Start(machine.path.clone()));
                    }
                });
            });
            ui.separator();
        }
        ui.horizontal(|ui| {
            let field =
                self.configuration.show(ui, host, "Configuration file", &["Start this file"]);
            let is_opened = parts::button(ui, "Start this file", Look::Normal).clicked()
                || parts::is_entered(ui, &field);
            let path = self.configuration.path.trim();
            if is_opened && !path.is_empty() {
                choice = Some(Choice::Start(path.to_owned()));
            }
        });
        ui.label(
            RichText::new("You can also start your Hyperion configuration files.").color(muted),
        );
        if host.abilities().make_machine
            && parts::button(ui, "Make a new machine", Look::Normal).clicked()
        {
            self.form = Some(NewMachine::default());
            ui.ctx().request_repaint();
        }
        choice
    }

    /// Shows the fields for an emulator that runs.
    ///
    /// - `ui`: the screen.
    fn show_connection(&mut self, ui: &mut Ui) -> Option<Choice> {
        ui.label(parts::bold("Connect to a running emulator", 20.0));
        ui.horizontal(|ui| {
            let address = parts::named_field(ui, &mut self.address, "Address", 300.0);
            let token = parts::named_field(ui, &mut self.token, "Token", 300.0);
            let is_clicked = ui
                .vertical(|ui| {
                    ui.add_space(26.0);
                    parts::button(ui, "Connect", Look::Normal).clicked()
                })
                .inner;
            let is_opened =
                is_clicked || parts::is_entered(ui, &address) || parts::is_entered(ui, &token);
            let token = Some(self.token.trim().to_owned()).filter(|token| !token.is_empty());
            is_opened.then(|| Choice::Connect { address: self.address.trim().to_owned(), token })
        })
        .inner
    }
}
