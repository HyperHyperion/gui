// SPDX-License-Identifier: AGPL-3.0-only
//! The form that makes a new machine.

use crate::host::Host;
use crate::parts::{self, Look};
use crate::theme::{Font, Theme};
use egui::{CentralPanel, Frame, Margin, Panel, RichText, ScrollArea, Ui};

/// An architecture, the systems for it, and the usual size of main storage.
const SYSTEMS: [(&str, &str, &str); 3] = [
    ("S/370", "MVS 3.8j, VM/370 or DOS/VS", "16M"),
    ("ESA/390", "OS/390, VM/ESA or VSE/ESA", "256M"),
    ("z/Arch", "Linux on Z, z/OS or z/VM", "4G"),
];

/// Devices that the user can select: their name, a description, and their lines in the file.
const DEVICES: [(&str, &str, &str); 5] = [
    (
        "Console",
        "3215, number 009. Its lines are on the page with the messages.",
        "[[device]]\nnumber = \"0009\"\ntype = \"3215-C\"\nargs = [\"/\"]\n",
    ),
    (
        "Card reader and punch",
        "3505 and 3525, numbers 00C and 00D",
        "[[device]]\nnumber = \"000C\"\ntype = \"3505\"\n\n\
         [[device]]\nnumber = \"000D\"\ntype = \"3525\"\nargs = [\"punch-00D.txt\", \"ascii\", \"append\"]\n",
    ),
    (
        "Printer",
        "1403, number 00E",
        "[[device]]\nnumber = \"000E\"\ntype = \"1403\"\nargs = [\"printer-00E.txt\", \"append\"]\n",
    ),
    (
        "Four terminals",
        "3270, numbers 0C0 to 0C3",
        "[[device]]\nnumber = \"00C0\"\ncount = 4\ntype = \"3270\"\n",
    ),
    ("Tape drive", "3420, number 480", "[[device]]\nnumber = \"0480\"\ntype = \"3420\"\n"),
];

/// The thing that the user does with the form.
pub enum Answer {
    /// Closes the form.
    Cancel,
    /// Makes the machine.
    Make {
        /// The path of the configuration file.
        path: String,
        /// The configuration.
        text: String,
    },
}

/// The form that makes a new machine.
pub struct NewMachine {
    name: String,
    /// The index of the architecture.
    system: usize,
    cpus: String,
    storage: String,
    /// The devices that the user wants.
    devices: [bool; DEVICES.len()],
    error: Option<String>,
}

impl Default for NewMachine {
    fn default() -> Self {
        Self {
            name: String::new(),
            system: 0,
            cpus: "1".into(),
            storage: SYSTEMS[0].2.into(),
            devices: [true; DEVICES.len()],
            error: None,
        }
    }
}

impl NewMachine {
    /// Returns the configuration, or the reason why the texts are not correct.
    fn configuration(&self) -> Result<String, String> {
        let cpus = self.cpus.trim().parse::<u8>().ok().filter(|count| *count > 0);
        let cpus = cpus.ok_or("The number of CPUs must be 1 or more.")?;
        let storage = self.storage.trim();
        let digits = storage.strip_suffix(['K', 'M', 'G', 'k', 'm', 'g']).unwrap_or_default();
        if digits.parse::<u32>().is_err() {
            return Err("Type the size of main storage with a unit, such as 16M or 4G.".into());
        }
        let machine = format!(
            "[machine]\narchitecture = \"{}\"\ncpus = {cpus}\nmain_storage = \"{storage}\"\n",
            SYSTEMS[self.system].0
        );
        let devices = DEVICES.iter().zip(self.devices).filter(|(_, is_wanted)| *is_wanted);
        Ok(devices.fold(machine, |text, (device, _)| format!("{text}\n{}", device.2)))
    }

    /// Shows the form. The result is the thing that the user does now.
    ///
    /// - `ui`: the window.
    /// - `host`: the computer.
    /// - `error`: the reason why the host did not make the machine.
    pub fn show(&mut self, ui: &mut Ui, host: &dyn Host, error: Option<&str>) -> Option<Answer> {
        let theme = Theme::of(ui);
        let margin = Margin::symmetric(72, 18);
        Panel::top("banner")
            .frame(Frame::new().fill(theme.surface).inner_margin(margin))
            .show_separator_line(false)
            .show(ui, |ui| {
                let title = RichText::new("Make a new machine").font(Font::Heading.size(24.0));
                ui.label(title);
            });
        let mut answer = None;
        let path = host.new_machine(&self.name);
        let frame = Frame::new().fill(theme.background).inner_margin(margin);
        Panel::bottom("answer").frame(frame).show(ui, |ui| {
            if let Some(error) = self.error.as_deref().or(error) {
                ui.label(parts::bold(error, 14.0).color(theme.error));
            }
            ui.horizontal(|ui| {
                if parts::button(ui, "Make machine", Look::Main).clicked() {
                    let path = path.as_ref().ok_or("Type a name for the machine.".to_owned());
                    match path.and_then(|path| Ok((path.clone(), self.configuration()?))) {
                        Ok((path, text)) => {
                            self.error = None;
                            answer = Some(Answer::Make { path, text });
                        }
                        Err(error) => self.error = Some(error),
                    }
                }
                if parts::button(ui, "Cancel", Look::Normal).clicked() {
                    answer = Some(Answer::Cancel);
                }
                if let Some(path) = &path {
                    let path = RichText::new(path).monospace().color(theme.muted);
                    ui.add(egui::Label::new(path).truncate());
                }
            });
        });
        CentralPanel::default().frame(frame).show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 12.0;
                parts::pair(ui, |left, right| {
                    self.show_system(left);
                    self.show_devices(right);
                });
            });
        });
        answer
    }

    /// Shows the fields for the name, the operating system and the size.
    ///
    /// - `ui`: the column.
    fn show_system(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        parts::named_field(ui, &mut self.name, "Name", width);
        ui.add_space(8.0);
        ui.label(parts::bold("Operating system", 16.0));
        for (index, (architecture, systems, storage)) in SYSTEMS.iter().enumerate() {
            let is_selected = self.system == index;
            let is_clicked =
                parts::explained(ui, architecture, |ui| ui.radio(is_selected, *systems).clicked());
            if is_clicked && !is_selected {
                // A size that the user typed stays.
                if self.storage == SYSTEMS[self.system].2 {
                    self.storage = (*storage).into();
                }
                self.system = index;
            }
        }
        ui.add_space(8.0);
        ui.label(parts::bold("Size", 16.0));
        parts::pair(ui, |left, right| {
            let width = left.available_width();
            parts::named_field(left, &mut self.cpus, "CPUs", width);
            parts::named_field(right, &mut self.storage, "Main storage", width);
        });
    }

    /// Shows the devices, and tells the user about the disks.
    ///
    /// - `ui`: the column.
    fn show_devices(&mut self, ui: &mut Ui) {
        ui.label(parts::bold("Devices", 16.0));
        for ((name, about, _), is_wanted) in DEVICES.iter().zip(&mut self.devices) {
            parts::explained(ui, about, |ui| ui.checkbox(is_wanted, *name));
        }
        ui.add_space(8.0);
        ui.label(parts::bold("Disks", 16.0));
        let text = "You add the disks in the next step. HyperHyperion does not contain an operating system. Use your own disk files.";
        ui.label(RichText::new(text).color(Theme::of(ui).muted));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_form_makes_a_configuration() {
        let mut form = NewMachine { storage: "32M".into(), ..NewMachine::default() };
        form.devices = [false, false, true, false, false];
        assert_eq!(
            form.configuration().unwrap(),
            "[machine]\narchitecture = \"S/370\"\ncpus = 1\nmain_storage = \"32M\"\n\n\
             [[device]]\nnumber = \"000E\"\ntype = \"1403\"\nargs = [\"printer-00E.txt\", \"append\"]\n"
        );
        for storage in ["", "M", "16", "16X", "16\"", "1ö"] {
            form.storage = storage.into();
            assert!(form.configuration().is_err(), "{storage}");
        }
        form.storage = "4G".into();
        form.cpus = "0".into();
        assert!(form.configuration().is_err());
    }
}
