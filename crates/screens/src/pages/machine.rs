// SPDX-License-Identifier: AGPL-3.0-only
//! The page of the complete machine.

use super::{Page, Path, Place};
use crate::parts::{self, Look};
use crate::session::{Destination, Scope};
use crate::theme::Theme;
use egui::{Grid, RichText, Ui, vec2};
use serde_json::Value;

/// The page of the complete machine.
pub struct MachinePage;

impl Page for MachinePage {
    fn show(&mut self, ui: &mut Ui, scope: &mut Scope, path: Path) {
        parts::pane(ui, parts::bold("Tasks for the machine", 16.0), |ui| {
            ui.horizontal(|ui| {
                if parts::button(ui, "Load", Look::Main).clicked() {
                    scope.next = Some(Destination::Home(Place::Load));
                }
                for (text, command) in [("Start CPUs", "startall"), ("Stop CPUs", "stopall")] {
                    if parts::button(ui, text, Look::Normal).clicked() {
                        scope.machine.command(command);
                    }
                }
            });
        });
        parts::body(ui, |ui| {
            path(ui, scope);
            ui.add_space(8.0);
            let machine = &*scope.machine;
            let property =
                |section: &str, name: &str| match machine.properties.get(section)?.get(name)? {
                    Value::String(text) => Some(text.clone()),
                    value => Some(value.to_string()),
                };
            let architecture = machine.cpus.first().map(|cpu| cpu.architecture.clone());
            let facts = [
                ("Architecture", architecture),
                ("CPUs", Some(machine.cpus.len().to_string())),
                ("Main storage", property("machine", "main_storage")),
                ("Devices", Some(machine.devices.len().to_string())),
                ("Terminal port", property("console", "port")),
                ("Speed", Some(format!("{:.1} MIPS", machine.mips()))),
            ];
            Grid::new("facts").num_columns(2).spacing(vec2(40.0, 12.0)).show(ui, |ui| {
                for (name, value) in facts {
                    if let Some(value) = value {
                        ui.label(RichText::new(name).color(Theme::of(ui).muted));
                        ui.label(value);
                        ui.end_row();
                    }
                }
            });
        });
    }
}
