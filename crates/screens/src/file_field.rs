// SPDX-License-Identifier: AGPL-3.0-only
//! A field for the name of a file.

use crate::{host::Host, parts};
use egui::{Response, Ui};
use std::sync::mpsc::{Receiver, TryRecvError};

/// A field for the name of a file, with a button to choose the file.
#[derive(Default)]
pub struct FileField {
    /// The name of the file.
    pub path: String,
    /// Gives the file that the user chooses in the window of the host.
    chosen: Option<Receiver<Option<String>>>,
}

impl FileField {
    /// Shows the field and the button. The result is the response of the field.
    ///
    /// - `ui`: the part of the window.
    /// - `host`: the host.
    /// - `label`: the name of the field.
    /// - `others`: the texts of the buttons that come after the field.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        host: &mut dyn Host,
        label: &str,
        others: &[&str],
    ) -> Response {
        self.show_with_hint(ui, host, label, label, others)
    }

    /// Shows the field and the button, with a hint in the empty field. The result is the response of
    /// the field.
    ///
    /// - `ui`: the part of the window.
    /// - `host`: the host.
    /// - `label`: the name of the field.
    /// - `hint`: the hint, such as the name that the program uses for an empty field.
    /// - `others`: the texts of the buttons that come after the field.
    pub fn show_with_hint(
        &mut self,
        ui: &mut Ui,
        host: &mut dyn Host,
        label: &str,
        hint: &str,
        others: &[&str],
    ) -> Response {
        self.read_choice();
        let can_choose = host.abilities().choose_files;
        let own = if can_choose { &["Choose file"][..] } else { &[] };
        let buttons = parts::buttons_width(ui, own) + parts::buttons_width(ui, others);
        let width = (ui.available_width() - buttons).max(120.0);
        let response = parts::field_with_hint(ui, &mut self.path, label, hint, width);
        if can_choose && parts::button(ui, "Choose file", parts::Look::Normal).clicked() {
            self.chosen = host.choose_file(ui.ctx(), label);
        }
        response
    }

    /// Takes the file that the user chose.
    fn read_choice(&mut self) {
        let Some(chosen) = &self.chosen else { return };
        match chosen.try_recv() {
            Ok(path) => {
                self.path = path.unwrap_or(std::mem::take(&mut self.path));
                self.chosen = None;
            }
            Err(TryRecvError::Disconnected) => self.chosen = None,
            Err(TryRecvError::Empty) => {}
        }
    }
}
