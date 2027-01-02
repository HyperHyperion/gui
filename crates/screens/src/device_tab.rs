// SPDX-License-Identifier: AGPL-3.0-only
//! The tabs that belong to one device.

use egui::Ui;
use gui_model::Machine;

/// A tab that belongs to one device, such as a terminal. The user can close it.
pub trait DeviceTab {
    /// Returns the name of the tab. Two tabs cannot have the same name.
    fn name(&self) -> String;

    /// Does the work that continues while the tab is not open.
    fn update(&mut self) {}

    /// Returns the address of the printer whose text the tab shows.
    fn printer(&self) -> Option<&str> {
        None
    }

    /// Shows the tab. The result is false if the user closes it.
    ///
    /// - `ui`: the part of the window below the header.
    /// - `machine`: the machine.
    fn show(&mut self, ui: &mut Ui, machine: &Machine) -> bool;
}
