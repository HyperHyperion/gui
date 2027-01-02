// SPDX-License-Identifier: AGPL-3.0-only
//! The page with the messages of the operating system and of the emulator.

use crate::file_field::FileField;
use crate::parts::{self, Look};
use crate::session::Scope;
use crate::theme::{Font, Theme};
use chrono::{DateTime, Local};
use egui::{FontId, Key, RichText, ScrollArea, Ui};
use gui_model::{Line, LineKind, Machine, Prompt};

/// The program that gets the line of the user.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Target {
    /// The operating system.
    #[default]
    System,
    /// The emulator.
    Emulator,
}

/// The page with the messages.
#[derive(Default)]
pub struct Messages {
    search: String,
    target: Target,
    line: String,
    is_urgent: bool,
    /// The lines that the user sent, and the index of the one that the field shows.
    history: Vec<String>,
    position: usize,
    tape: FileField,
    /// The prompt that the field shows the start of an answer for.
    answered: Option<Prompt>,
}

impl Messages {
    /// Shows the page.
    ///
    /// - `ui`: the page.
    /// - `scope`: the machine and the host.
    pub fn show(&mut self, ui: &mut Ui, scope: &mut Scope) {
        let prompt = scope.machine.prompts.open().last().cloned();
        if prompt != self.answered {
            if let Some(answer) = prompt.as_ref().and_then(Prompt::answer) {
                self.line = answer;
                self.target = Target::System;
            }
            self.answered.clone_from(&prompt);
        }
        if scope.machine.closed.is_none() {
            self.show_pane(ui, scope, prompt.as_ref());
        }
        parts::body(ui, |ui| {
            parts::search(ui, &mut self.search, "Find in the messages");
            ui.separator();
            show_lines(ui, scope.machine, &self.search);
        });
    }

    /// Shows the pane with the line for the user, or the form for a tape.
    ///
    /// - `ui`: the page.
    /// - `scope`: the machine and the host.
    /// - `prompt`: the newest thing that the operating system needs.
    fn show_pane(&mut self, ui: &mut Ui, scope: &mut Scope, prompt: Option<&Prompt>) {
        let muted = Theme::of(ui).muted;
        let (title, hint) = match prompt {
            None => ("Command".to_owned(), None),
            Some(Prompt::Parameters) => (
                "MVS asks for the system parameters".to_owned(),
                Some(
                    "To start with a new link pack area, send r 0,clpa. To use the last one, send r 0.",
                ),
            ),
            Some(Prompt::Reply { text, .. }) => (format!("The system asks: {text}"), None),
            Some(Prompt::Tape { drive, volume }) => {
                (format!("The system asks for tape {volume} in drive {drive}"), None)
            }
        };
        parts::pane(ui, parts::bold(title, 16.0), |ui| {
            if let Some(hint) = hint {
                ui.label(RichText::new(hint).color(muted));
            }
            if let Some(Prompt::Tape { drive, .. }) = prompt {
                ui.horizontal(|ui| {
                    self.tape.show(ui, scope.host, "Tape file", &["Put in drive"]);
                    if parts::button(ui, "Put in drive", Look::Main).clicked()
                        && !self.tape.path.is_empty()
                    {
                        scope.machine.insert(drive, &self.tape.path);
                        self.tape.path.clear();
                    }
                });
            }
            self.show_line(ui, scope.machine, prompt.and_then(Prompt::answer).is_some());
        });
    }

    /// Shows the line where the user types.
    ///
    /// - `ui`: the pane.
    /// - `machine`: the machine.
    /// - `is_reply`: true if the operating system waits for a reply.
    fn show_line(&mut self, ui: &mut Ui, machine: &mut Machine, is_reply: bool) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let targets = [(Target::System, "System"), (Target::Emulator, "Emulator")];
            parts::choose(ui, &mut self.target, &targets);
            let text =
                if is_reply && self.target == Target::System { "Send reply" } else { "Send" };
            let width = ui.available_width() - parts::buttons_width(ui, &[text]);
            let field = parts::field(ui, &mut self.line, "Command", width);
            if field.has_focus() {
                self.browse(ui);
            }
            let look = if self.line.is_empty() { Look::Normal } else { Look::Main };
            let is_sent = parts::button(ui, text, look).clicked() || parts::is_entered(ui, &field);
            if is_sent && !self.line.is_empty() {
                self.send(machine);
                field.request_focus();
            }
        });
        // Only the service processor knows urgent commands.
        if self.target == Target::System && machine.window_console().is_none() {
            ui.checkbox(&mut self.is_urgent, "Urgent command");
        }
    }

    /// Sends the line.
    ///
    /// - `machine`: the machine.
    fn send(&mut self, machine: &mut Machine) {
        let line = std::mem::take(&mut self.line);
        match self.target {
            Target::System => machine.tell_system(&line, std::mem::take(&mut self.is_urgent)),
            Target::Emulator => machine.command(&line),
        }
        self.history.retain(|old| *old != line);
        self.history.push(line);
        self.position = self.history.len();
    }

    /// Shows an older or a newer line of the user after the key Up or Down.
    ///
    /// - `ui`: the pane.
    fn browse(&mut self, ui: &Ui) {
        let (up, down) =
            ui.input(|input| (input.key_pressed(Key::ArrowUp), input.key_pressed(Key::ArrowDown)));
        let position = match (up, down) {
            (true, false) => self.position.saturating_sub(1),
            (false, true) => (self.position + 1).min(self.history.len()),
            _ => return,
        };
        self.position = position;
        self.line = self.history.get(position).cloned().unwrap_or_default();
    }
}

/// Shows the lines of the log. It draws only the visible ones.
///
/// - `ui`: the page.
/// - `machine`: the machine.
/// - `search`: shows only the lines with this text.
fn show_lines(ui: &mut Ui, machine: &Machine, search: &str) {
    let found = (!search.is_empty()).then(|| machine.log.find(search));
    let count = found.as_ref().map_or(machine.log.lines().len(), Vec::len);
    if count == 0 {
        let text = if search.is_empty() {
            "There are no messages yet."
        } else {
            "No message contains this text."
        };
        ui.label(RichText::new(text).color(Theme::of(ui).muted));
        return;
    }
    ui.spacing_mut().item_spacing = egui::vec2(14.0, 7.0);
    let height = ui.text_style_height(&egui::TextStyle::Monospace);
    ScrollArea::both().auto_shrink(false).stick_to_bottom(true).show_rows(
        ui,
        height,
        count,
        |ui, rows| {
            for index in rows {
                show_line(
                    ui,
                    found.as_ref().map_or(&machine.log.lines()[index], |found| found[index]),
                );
            }
        },
    );
}

/// Shows one line of the log.
///
/// - `ui`: the list.
/// - `line`: the line.
fn show_line(ui: &mut Ui, line: &Line) {
    let theme = Theme::of(ui);
    let time = i64::try_from(line.time).ok().and_then(DateTime::from_timestamp_millis);
    let time = time.map(|time| time.with_timezone(&Local).format("%H:%M:%S").to_string());
    let (font, color) = match line.kind {
        LineKind::System => (FontId::monospace(13.0), theme.text),
        LineKind::Emulator => (FontId::monospace(13.0), theme.muted),
        LineKind::User => (Font::BoldCode.size(13.0), theme.text),
        LineKind::Error => (Font::BoldCode.size(13.0), theme.error),
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new(time.unwrap_or_default()).monospace().color(theme.muted));
        ui.add(egui::Label::new(RichText::new(&line.text).font(font).color(color)).extend());
    });
}
