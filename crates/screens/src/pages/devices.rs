// SPDX-License-Identifier: AGPL-3.0-only
//! The page with a group of devices.

use super::{Group, Page, Path};
use crate::file_field::FileField;
use crate::icon::Icon;
use crate::parts::{self, Look, Table};
use crate::session::{Destination, Scope};
use crate::theme::Theme;
use egui::{RichText, Ui};
use gui_model::{Device, DeviceKind, DeviceStatus, Prompts};

/// The page with a group of devices.
pub struct Devices {
    group: Group,
    filter: String,
    /// The address of the selected device.
    selected: Option<String>,
    file: FileField,
}

impl Devices {
    /// Makes the page.
    ///
    /// - `group`: the group.
    pub fn new(group: Group) -> Self {
        Self { group, filter: String::new(), selected: None, file: FileField::default() }
    }

    /// Selects a device.
    ///
    /// - `address`: its address.
    fn select(&mut self, address: &str) {
        if self.selected.as_deref() != Some(address) {
            self.selected = Some(address.to_owned());
            self.file = FileField::default();
        }
    }

    /// Returns true if the filter permits a device.
    ///
    /// - `device`: the device.
    fn permits(&self, device: &Device) -> bool {
        let filter = self.filter.trim().to_lowercase();
        let texts = [device.address.as_str(), &device.model, device.kind.name(), &device.source];
        texts.iter().any(|text| text.to_lowercase().contains(&filter))
    }

    /// Shows the tasks for a device.
    ///
    /// - `ui`: the page.
    /// - `scope`: the machine and the host.
    /// - `device`: the device.
    fn show_tasks(&mut self, ui: &mut Ui, scope: &mut Scope, device: &Device) {
        let wanted = scope.machine.prompts.tape_for(device).map(str::to_owned);
        let (label, action) = match device.kind {
            DeviceKind::Tape => ("Tape file", "Put in drive"),
            DeviceKind::Reader => ("File with cards", "Put in reader"),
            DeviceKind::Printer | DeviceKind::Punch => ("Output file", "Use this file"),
            DeviceKind::Terminal => return show_terminal(ui, scope, device),
            _ => return,
        };
        let title = match wanted {
            Some(volume) => format!("Drive {}: the system asks for tape {volume}", device.number()),
            None => format!("{} {}", device.kind.name(), device.number()),
        };
        parts::pane(ui, parts::bold(title, 16.0), |ui| {
            ui.horizontal(|ui| {
                let can_remove =
                    device.kind == DeviceKind::Tape && device.status == DeviceStatus::Ready;
                let buttons = [action, "Remove tape"];
                let buttons = &buttons[..1 + usize::from(can_remove)];
                let field = self.file.show(ui, scope.host, label, buttons);
                let is_done = parts::button(ui, action, Look::Main).clicked()
                    || parts::is_entered(ui, &field);
                if is_done && !self.file.path.trim().is_empty() {
                    scope.machine.insert(&device.address, &self.file.path);
                    self.file.path.clear();
                }
                if can_remove && parts::button(ui, "Remove tape", Look::Normal).clicked() {
                    scope.machine.insert(&device.address, "*");
                }
            });
        });
    }
}

impl Page for Devices {
    fn show(&mut self, ui: &mut Ui, scope: &mut Scope, path: Path) {
        // A drive that waits for a tape is the most urgent thing.
        if self.selected.is_none() {
            let waits = |device: &&Device| scope.machine.prompts.tape_for(device).is_some();
            let waiting = scope.machine.devices_of(self.group.kinds()).find(waits);
            if let Some(address) = waiting.map(|device| device.address.clone()) {
                self.select(&address);
            }
        }
        let all = scope.machine.devices_of(self.group.kinds());
        let devices: Vec<Device> = all.filter(|device| self.permits(device)).cloned().collect();
        let index =
            devices.iter().position(|device| Some(&device.address) == self.selected.as_ref());
        if let Some(index) = index {
            self.show_tasks(ui, scope, &devices[index]);
        }
        parts::body(ui, |ui| {
            path(ui, scope);
            ui.horizontal(|ui| {
                parts::search(ui, &mut self.filter, "Filter by number, type or file");
                let count = match devices.len() {
                    1 => "1 device".to_owned(),
                    count => format!("{count} devices"),
                };
                ui.label(RichText::new(count).color(Theme::of(ui).muted));
            });
            if devices.is_empty() {
                let text = if self.filter.is_empty() {
                    "The machine has no devices."
                } else {
                    "No device agrees with the filter."
                };
                ui.label(text);
                return;
            }
            let prompts = &scope.machine.prompts;
            if let Some(row) = show_table(ui, &devices, index, Some(prompts)) {
                self.select(&devices[row].address);
            }
        });
    }
}

/// Shows the tasks for a 3270 terminal.
///
/// - `ui`: the page.
/// - `scope`: the machine and the host.
/// - `device`: the terminal.
fn show_terminal(ui: &mut Ui, scope: &mut Scope, device: &Device) {
    let number = device.number();
    let is_own = scope.terminals.iter().any(|terminal| terminal == number);
    parts::pane(ui, parts::bold(format!("Terminal {number}"), 16.0), |ui| {
        if device.model != "3270" {
            ui.label("Connect a program for 3270 printers to this device.");
        } else if device.status == DeviceStatus::Connected && !is_own {
            ui.label(format!("A client at {} uses this terminal.", device.source));
        } else if !scope.host.abilities().open_terminals {
            let port = scope.machine.terminal_port();
            ui.label(format!("Connect a 3270 program to port {port} of the emulator."));
        } else if parts::button(ui, "Open the terminal", Look::Main).clicked() {
            scope.next = Some(Destination::Terminal(number.to_owned()));
        }
    });
}

/// Shows a table of devices. The result is the index of the device that the user selected now.
///
/// - `ui`: the page.
/// - `devices`: the devices.
/// - `selected`: the index of the selected device.
/// - `prompts`: the things that the operating system needs. With `None`, the table has no column
///   for the state.
pub fn show_table(
    ui: &mut Ui,
    devices: &[Device],
    selected: Option<usize>,
    prompts: Option<&Prompts>,
) -> Option<usize> {
    const COLUMNS: [(&str, f32); 5] = [
        ("Number", 14.0),
        ("Device", 17.0),
        ("Type", 11.0),
        ("File or address", 34.0),
        ("Status", 23.0),
    ];
    let names: Vec<_> = devices
        .iter()
        .map(|device| format!("{} {}", device.kind.name(), device.number()))
        .collect();
    let columns = if prompts.is_some() { &COLUMNS[..] } else { &COLUMNS[..4] };
    let table = Table { columns, rows: &names, selected };
    table.show(ui, ui.available_height(), |ui, row, column| {
        let device = &devices[row];
        match (column, prompts) {
            (0, _) => {
                Icon::of(device.kind).show(ui, 19.0, Theme::of(ui).text);
                ui.label(RichText::new(device.number()).monospace());
            }
            (1, _) => _ = ui.label(RichText::new(device.kind.name()).size(14.0)),
            (2, _) => _ = ui.label(RichText::new(&device.model).size(14.0)),
            (4, Some(prompts)) => {
                let (icon, text) = match device.status {
                    _ if prompts.tape_for(device).is_some() => (Icon::Wait, "Waits for a tape"),
                    DeviceStatus::Ready => (Icon::Good, "Ready"),
                    DeviceStatus::Connected => (Icon::Good, "Connected"),
                    DeviceStatus::Empty => (Icon::Off, "Empty"),
                    DeviceStatus::Free => (Icon::Off, "Free"),
                };
                parts::state(ui, icon, text);
            }
            _ => _ = ui.label(RichText::new(&device.source).monospace()),
        }
    })
}
