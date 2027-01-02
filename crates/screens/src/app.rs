// SPDX-License-Identifier: AGPL-3.0-only
//! The complete window.

use crate::host::{Connection, Host};
use crate::session::{Owner, Session};
use crate::start::{Choice, Start};
use crate::theme;
use egui::{Context, Ui};
use gui_model::Machine;
use gui_protocol::{Client, Transport};

/// The complete window. It shows the first screen or a machine.
pub struct App {
    host: Box<dyn Host>,
    start: Start,
    session: Option<Session>,
    error: Option<String>,
}

impl App {
    /// Makes the window with the first screen.
    ///
    /// - `ctx`: the context of the window. It gets the fonts and the colors.
    /// - `host`: the computer or the browser.
    pub fn new(ctx: &Context, host: impl Host + 'static) -> Self {
        theme::install(ctx);
        Self { host: Box::new(host), start: Start::default(), session: None, error: None }
    }

    /// Opens a machine without the first screen.
    ///
    /// - `name`: the name of the machine.
    /// - `transport`: the connection to its emulator.
    /// - `token`: the token of a TCP port.
    pub fn open(&mut self, name: &str, transport: impl Transport + 'static, token: Option<String>) {
        let machine = Machine::new(Client::new(transport), token);
        self.session = Some(Session::new(name.to_owned(), machine, Owner::User));
    }

    /// Starts a machine from a configuration file.
    ///
    /// - `ctx`: the context of the window.
    /// - `configuration`: the path of the file.
    pub fn start(&mut self, ctx: &Context, configuration: &str) {
        let connection = self.host.start(ctx, configuration);
        let owner = Owner::Window(configuration.to_owned());
        self.open_result(&machine_name(configuration), connection, None, owner);
    }

    /// Opens a machine, or keeps the reason why this is not possible.
    ///
    /// - `name`: the name of the machine.
    /// - `connection`: the result of the host.
    /// - `token`: the token of a TCP port.
    /// - `owner`: the one who started the emulator.
    fn open_result(
        &mut self,
        name: &str,
        connection: Connection,
        token: Option<String>,
        owner: Owner,
    ) {
        match connection {
            Ok(transport) => {
                self.error = None;
                let machine = Machine::new(Client::new(transport), token);
                self.session = Some(Session::new(name.to_owned(), machine, owner));
            }
            Err(error) => self.error = Some(error),
        }
    }

    /// Draws the window. Call it for each frame.
    ///
    /// - `ui`: the complete window, without a margin.
    pub fn show(&mut self, ui: &mut Ui) {
        if let Some(session) = &mut self.session {
            if !session.show(ui, self.host.as_mut()) {
                self.session = None;
                ui.ctx().request_repaint();
            }
            return;
        }
        match self.start.show(ui, self.host.as_mut(), self.error.as_deref()) {
            Some(Choice::Start(path)) => self.start(ui.ctx(), &path),
            Some(Choice::Connect { address, token }) => {
                let connection = self.host.connect(ui.ctx(), &address);
                self.open_result(&address, connection, token, Owner::User);
            }
            Some(Choice::Make { path, text }) => {
                self.error = self.host.make_machine(&path, &text).err();
                if self.error.is_none() {
                    self.start(ui.ctx(), &path);
                    if let Some(session) = &mut self.session {
                        session.add_device();
                    }
                }
            }
            None => return,
        }
        ui.ctx().request_repaint();
    }
}

/// Returns the name of a machine: the name of its configuration file, or of the directory if the
/// file has a usual name.
///
/// - `path`: the path of the configuration file.
pub fn machine_name(path: &str) -> String {
    const USUAL: [&str; 3] = ["machine", "hyperhyperion", "hercules"];
    let mut parts = path.rsplit(['/', '\\']).filter(|part| !part.is_empty());
    let file = parts.next().unwrap_or(path);
    let name = file.rsplit_once('.').map_or(file, |(name, _)| name);
    match parts.next() {
        Some(directory) if USUAL.contains(&name) => directory.to_owned(),
        _ => name.to_owned(),
    }
}

/// Returns the last part of a path.
///
/// - `path`: the path.
pub(crate) fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_gives_the_name() {
        for (path, name) in [
            ("/home/me/tk4/machine.toml", "tk4"),
            (r"C:\machines\linux\hercules.cnf", "linux"),
            ("mvs38j.toml", "mvs38j"),
            ("machine.toml", "machine"),
        ] {
            assert_eq!(machine_name(path), name);
        }
    }
}
