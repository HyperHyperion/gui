// SPDX-License-Identifier: AGPL-3.0-only
//! The page that starts an operating system.

use super::{Page, Path, devices};
use crate::parts::{self, Look};
use crate::session::{Destination, Scope};
use egui::Ui;
use gui_model::{Device, DeviceKind};

/// The page that starts an operating system.
#[derive(Default)]
pub struct Load {
    /// The address of the device that the user selected.
    selected: Option<String>,
    parameter: String,
    must_clear: bool,
}

impl Load {
    /// Returns the command for the emulator.
    ///
    /// - `device`: the device with the operating system.
    fn command(&self, device: &Device) -> String {
        let mut line = format!("ipl {}", device.number());
        if self.must_clear {
            line.push_str(" clear");
        }
        if !self.parameter.trim().is_empty() {
            line = format!("{line} loadparm {}", self.parameter.trim());
        }
        line
    }
}

impl Page for Load {
    fn show(&mut self, ui: &mut Ui, scope: &mut Scope, path: Path) {
        let kinds = [DeviceKind::Disk, DeviceKind::Tape, DeviceKind::Reader];
        let devices: Vec<Device> = scope.machine.devices_of(&kinds).cloned().collect();
        // With more disks, nobody knows which one has the operating system.
        let mut disks = (0..devices.len()).filter(|index| devices[*index].kind == DeviceKind::Disk);
        let only_disk = disks.next().filter(|_| disks.next().is_none());
        let index = devices
            .iter()
            .position(|device| Some(&device.address) == self.selected.as_ref())
            .or(only_disk);
        if let Some(device) = index.map(|index| &devices[index]) {
            let name = format!("{} {}", device.kind.name(), device.number()).to_lowercase();
            let is_running = scope.machine.is_running();
            let title = if is_running { "The system is running" } else { "Start the system" };
            parts::pane(ui, parts::bold(title, 16.0), |ui| {
                if is_running {
                    ui.label("A load stops the system immediately, and its programs can lose data. Shut down the system first.");
                }
                let look = if is_running { Look::Danger } else { Look::Main };
                if parts::button(ui, &format!("Load from {name}"), look).clicked() {
                    scope.machine.command(&self.command(device));
                    scope.next = Some(Destination::Messages);
                }
            });
        }
        parts::body(ui, |ui| {
            path(ui, scope);
            if devices.is_empty() {
                ui.label("The machine has no disk, tape drive or card reader.");
                return;
            }
            ui.horizontal(|ui| {
                parts::named_field(ui, &mut self.parameter, "Load parameter (optional)", 300.0);
                ui.vertical(|ui| {
                    ui.add_space(34.0);
                    ui.checkbox(&mut self.must_clear, "Clear main storage first");
                });
            });
            ui.label(parts::bold("Select the device that has the operating system", 14.0));
            if let Some(row) = devices::show_table(ui, &devices, index, None) {
                self.selected = Some(devices[row].address.clone());
            }
        });
    }
}
