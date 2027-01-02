// SPDX-License-Identifier: AGPL-3.0-only
//! The things that the screens can do on this computer.

use crate::recent::Recent;
use eframe::egui::Context;
use etcetera::BaseStrategy;
use gui_link::Link;
use gui_screens::{Abilities, Connection, Host, MachineFile, machine_name};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::thread;

/// The environment variable with the path of the emulator.
const VARIABLE: &str = "HYPERHYPERION";

/// This computer.
pub struct Computer {
    recent: Recent,
}

impl Computer {
    /// Reads the list of machines.
    pub fn new() -> Self {
        let settings = etcetera::choose_base_strategy().ok();
        let file = settings.map(|all| all.config_dir().join("hyperhyperion/machines.txt"));
        Self { recent: Recent::read(file) }
    }
}

impl Host for Computer {
    fn abilities(&self) -> Abilities {
        Abilities { start_emulator: true, connect: true, choose_files: true }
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
        // The machine also operates if the list is not writable.
        let _ = self.recent.add(&path.to_string_lossy());
        Ok(Box::new(link))
    }

    fn connect(&mut self, ctx: &Context, address: &str) -> Connection {
        let ctx = ctx.clone();
        Ok(Box::new(Link::connect(address, move || ctx.request_repaint())))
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
