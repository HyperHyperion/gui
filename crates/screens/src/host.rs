// SPDX-License-Identifier: AGPL-3.0-only
//! The things that depend on the computer or on the browser.

use egui::Context;
use gui_protocol::Transport;
use std::sync::mpsc::Receiver;

/// The things that a host can do. The screens do not show the other tasks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Abilities {
    /// The host can start an emulator.
    pub start_emulator: bool,
    /// The host can make the configuration file of a new machine.
    pub make_machine: bool,
    /// The host can connect to an emulator at an address.
    pub connect: bool,
    /// The user can choose a file with a window of the host.
    pub choose_files: bool,
    /// The host can open a connection to the terminal port of the emulator.
    pub open_terminals: bool,
}

/// The connection to an emulator, or the reason why there is none.
pub type Connection = Result<Box<dyn Transport>, String>;

/// A configuration file that the user opened before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineFile {
    /// The name of the machine.
    pub name: String,
    /// The path of the file.
    pub path: String,
}

/// The computer or the browser. No function waits.
pub trait Host {
    /// Returns the things that this host can do.
    fn abilities(&self) -> Abilities;

    /// Returns the configuration files that the user opened before. The newest one is first.
    fn machines(&self) -> Vec<MachineFile> {
        Vec::new()
    }

    /// Starts an emulator.
    ///
    /// - `ctx`: the window. It must draw again after each signal of the connection.
    /// - `configuration`: the path of the configuration file.
    fn start(&mut self, ctx: &Context, configuration: &str) -> Connection {
        let _ = (ctx, configuration);
        Err("This version cannot start an emulator".into())
    }

    /// Returns the path of the configuration file for a new machine. `None` is for a name without
    /// letters, and for a host that cannot make a machine.
    ///
    /// - `name`: the name of the machine. It can be empty.
    fn new_machine(&self, name: &str) -> Option<String> {
        let _ = name;
        None
    }

    /// Writes the configuration file of a new machine. It does not replace a file.
    ///
    /// - `path`: the path of the file.
    /// - `text`: the configuration.
    fn make_machine(&mut self, path: &str, text: &str) -> Result<(), String> {
        let _ = (path, text);
        Err("This version cannot make a machine".into())
    }

    /// Prepares a configuration file before the emulator writes it again: the first file stays with
    /// the extension `old`. The result is the absolute path of the file.
    ///
    /// - `path`: the path of the file.
    fn keep_configuration(&mut self, path: &str) -> Result<String, String> {
        let _ = path;
        Err("This version cannot change the configuration file".into())
    }

    /// Connects to an emulator that runs.
    ///
    /// - `ctx`: the window. It must draw again after each signal of the connection.
    /// - `address`: the host and the port.
    fn connect(&mut self, ctx: &Context, address: &str) -> Connection {
        let _ = (ctx, address);
        Err("This version cannot connect to an address".into())
    }

    /// Connects again to the emulator of a connection that ended. The window does this at intervals.
    /// `None` is for a host where the user must do this.
    ///
    /// - `ctx`: the window. It must draw again after each signal of the connection.
    fn connect_again(&mut self, ctx: &Context) -> Option<Connection> {
        let _ = ctx;
        None
    }

    /// Opens a connection to the terminal port of the emulator that the host started or connected to
    /// last.
    ///
    /// - `ctx`: the window. It must draw again after each signal of the connection.
    /// - `port`: the number of the port.
    fn open_terminal(&mut self, ctx: &Context, port: u16) -> Option<Box<dyn Transport<Vec<u8>>>> {
        let _ = (ctx, port);
        None
    }

    /// Lets the user choose a file. The path comes later. It is `None` if the user chose no file.
    ///
    /// - `ctx`: the window. It must draw again after the choice.
    /// - `title`: the title of the window for the choice.
    fn choose_file(&mut self, ctx: &Context, title: &str) -> Option<Receiver<Option<String>>> {
        let _ = (ctx, title);
        None
    }
}
