// SPDX-License-Identifier: AGPL-3.0-only
//! The things that the screens can do on this computer.

use crate::recent::Recent;
use eframe::egui::Context;
use etcetera::BaseStrategy;
use gui_link::Link;
use gui_protocol::Transport;
use gui_screens::{Abilities, Connection, Host, MachineFile, machine_name};
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::thread;

/// The environment variable with the path of the emulator.
const VARIABLE: &str = "HYPERHYPERION";

/// The address of this computer.
const LOCAL: &str = "127.0.0.1";

/// This computer.
pub struct Computer {
    recent: Recent,
    /// The directory of the user.
    home: Option<PathBuf>,
    /// The name or the address of the computer with the emulator.
    emulator: String,
}

impl Computer {
    /// Reads the list of machines.
    pub fn new() -> Self {
        let settings = etcetera::choose_base_strategy().ok();
        let file = settings.map(|all| all.config_dir().join("hyperhyperion/machines.txt"));
        let home = etcetera::home_dir().ok();
        Self { recent: Recent::read(file), home, emulator: LOCAL.into() }
    }
}

impl Host for Computer {
    fn abilities(&self) -> Abilities {
        Abilities {
            start_emulator: true,
            make_machine: true,
            connect: true,
            choose_files: true,
            open_terminals: true,
        }
    }

    fn machines(&self) -> Vec<MachineFile> {
        let machine = |path: &str| MachineFile { name: machine_name(path), path: path.to_owned() };
        self.recent.paths().map(machine).collect()
    }

    fn start(&mut self, ctx: &Context, configuration: &str) -> Connection {
        let path = std::path::absolute(configuration).map_err(|error| error.to_string())?;
        if !path.is_file() {
            return Err(format!("There is no file {}", path.display()));
        }
        let ctx = ctx.clone();
        let link = Link::start(&emulator(), &path, move || ctx.request_repaint());
        let link = link.map_err(|error| {
            format!(
                "The emulator does not start: {error}. Set {VARIABLE} to the path of the emulator."
            )
        })?;
        self.emulator = LOCAL.into();
        // The machine also operates if the list is not writable.
        let _ = self.recent.add(&path.to_string_lossy());
        Ok(Box::new(link))
    }

    fn new_machine(&self, name: &str) -> Option<String> {
        // All systems accept these characters in a name.
        let letter = |one: char| if one.is_alphanumeric() { one } else { '-' };
        let name: String = name.trim().chars().map(letter).collect();
        let name = name.trim_matches('-').to_lowercase();
        if name.is_empty() {
            return None;
        }
        let directory = self.home.as_ref()?.join("HyperHyperion").join(name);
        Some(directory.join("machine.toml").to_string_lossy().into_owned())
    }

    fn make_machine(&mut self, path: &str, text: &str) -> Result<(), String> {
        let error = |error: std::io::Error| match error.kind() {
            ErrorKind::AlreadyExists => format!("{path} exists already. Type a different name."),
            _ => format!("The program cannot write {path}: {error}"),
        };
        if let Some(directory) = Path::new(path).parent() {
            fs::create_dir_all(directory).map_err(error)?;
        }
        let mut file = File::create_new(path).map_err(error)?;
        file.write_all(text.as_bytes()).map_err(error)
    }

    fn keep_configuration(&mut self, path: &str) -> Result<String, String> {
        let path = std::path::absolute(path).map_err(|error| error.to_string())?;
        let path = path.to_string_lossy().into_owned();
        let old = format!("{path}.old");
        if !Path::new(&old).exists() {
            fs::copy(&path, &old)
                .map_err(|error| format!("The program cannot write {old}: {error}"))?;
        }
        Ok(path)
    }

    fn connect(&mut self, ctx: &Context, address: &str) -> Connection {
        // An address of IPv6 has more than one colon, and brackets: [::1]:4000.
        self.emulator = address.rsplit_once(':').map_or(address, |(host, _)| host).to_owned();
        let ctx = ctx.clone();
        Ok(Box::new(Link::connect(address, move || ctx.request_repaint())))
    }

    fn open_terminal(&mut self, ctx: &Context, port: u16) -> Option<Box<dyn Transport<Vec<u8>>>> {
        let ctx = ctx.clone();
        let address = format!("{}:{port}", self.emulator);
        Some(Box::new(Link::connect(&address, move || ctx.request_repaint())))
    }

    fn choose_file(&mut self, ctx: &Context, title: &str) -> Option<Receiver<Option<String>>> {
        let (sender, receiver) = channel();
        let ctx = ctx.clone();
        // Some systems open the dialog only from the thread of the window. The wait is in a
        // different thread, and the window continues.
        let dialog = rfd::AsyncFileDialog::new().set_title(title).pick_file();
        thread::spawn(move || {
            let file = pollster::block_on(dialog);
            let _ = sender.send(file.map(|file| file.path().to_string_lossy().into_owned()));
            ctx.request_repaint();
        });
        Some(receiver)
    }
}

/// Returns the path of the emulator: the one in the environment variable, the one in the directory
/// of this program, or the name for a search in `PATH`.
fn emulator() -> PathBuf {
    if let Some(path) = std::env::var_os(VARIABLE) {
        return path.into();
    }
    let name = format!("hyperhyperion{}", std::env::consts::EXE_SUFFIX);
    let program = std::env::current_exe().unwrap_or_default();
    let neighbor = program.parent().map(|directory| directory.join(&name));
    neighbor.filter(|path| path.is_file()).unwrap_or_else(|| Path::new(&name).to_owned())
}
