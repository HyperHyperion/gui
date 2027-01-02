// SPDX-License-Identifier: AGPL-3.0-only
//! A change of the machine that needs more than one request.

use crate::session::Scope;
use crate::theme::Theme;
use crate::{app, parts};
use egui::Ui;
use gui_protocol::Request;

/// A change of the machine. It can also write the change to the configuration file.
#[derive(Default)]
pub struct Task {
    /// The choice of the user, if there is one.
    must_save: Option<bool>,
    is_started: bool,
    error: Option<String>,
}

impl Task {
    /// Returns true if the change also goes to the configuration file. Without a choice of the
    /// user, this is true only for the formats of HyperHyperion, because a file of Hyperion can
    /// have variables and other files, which the emulator does not write again.
    ///
    /// - `configuration`: the path of the file.
    fn must_save(&self, configuration: &str) -> bool {
        let extension = configuration.rsplit('.').next().unwrap_or_default().to_lowercase();
        let is_own = ["toml", "yaml", "yml", "json"].contains(&extension.as_str());
        self.must_save.unwrap_or(is_own)
    }

    /// Starts the change.
    ///
    /// - `scope`: the machine and the host.
    /// - `requests`: the requests, or the reason why the texts of the user are not correct.
    pub fn start(&mut self, scope: &mut Scope, requests: Result<Vec<Request>, String>) {
        let requests = requests.and_then(|mut requests| {
            if let Some(configuration) = scope.configuration.filter(|file| self.must_save(file)) {
                let file = scope.host.keep_configuration(configuration)?;
                requests.push(Request::Save { file, replace: true });
            }
            Ok(requests)
        });
        self.error = None;
        match requests {
            Ok(requests) => {
                scope.machine.start_job(requests);
                self.is_started = true;
            }
            Err(error) => self.error = Some(error),
        }
    }

    /// Looks for the end of the change. The result is true one time after a good end.
    ///
    /// - `scope`: the machine and the host.
    pub fn update(&mut self, scope: &mut Scope) -> bool {
        if !self.is_started || scope.machine.is_busy() {
            return false;
        }
        self.is_started = false;
        self.error = scope.machine.take_job_result().and_then(Result::err);
        self.error.is_none()
    }

    /// Returns true until the change ends.
    pub fn is_active(&self) -> bool {
        self.is_started
    }

    /// Shows the last error.
    ///
    /// - `ui`: the part of the window.
    pub fn show_error(&self, ui: &mut Ui) {
        if let Some(error) = &self.error {
            ui.label(parts::bold(error, 14.0).color(Theme::of(ui).error));
        }
    }

    /// Shows the field that also writes the change to the configuration file. Without a known file,
    /// it shows nothing.
    ///
    /// - `ui`: the part of the window.
    /// - `scope`: the machine and the host.
    pub fn show_save(&mut self, ui: &mut Ui, scope: &Scope) {
        let Some(configuration) = scope.configuration else { return };
        let file = app::file_name(configuration);
        let mut must_save = self.must_save(configuration);
        let text = match must_save {
            true => format!(
                "This writes {file} again, without its comments. The first file stays as {file}.old."
            ),
            false => "The change is there only until the emulator ends.".to_owned(),
        };
        parts::explained(ui, &text, |ui| {
            let text = "Keep this change after the machine ends";
            if ui.checkbox(&mut must_save, text).clicked() {
                self.must_save = Some(must_save);
            }
        });
    }
}
