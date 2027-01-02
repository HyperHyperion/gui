// SPDX-License-Identifier: AGPL-3.0-only
//! The page with the properties of the machine.

use super::{Page, Path};
use crate::parts::{self, Look};
use crate::session::Scope;
use crate::task::Task;
use crate::theme::Theme;
use egui::{RichText, ScrollArea, Ui, vec2};
use gui_model::{CpuState, Machine, quoted};
use gui_protocol::{PropertyRule, Request};
use std::collections::BTreeMap;

/// The smallest width of a field. The page has as many columns as possible.
const WIDTH: f32 = 210.0;

/// The sections, and their names on the page.
const SECTIONS: [(&str, &str); 4] = [
    ("machine", "Machine"),
    ("clock", "Clock"),
    ("console", "Terminals"),
    ("sharing", "Disks for other emulators"),
];

/// The values of a switch.
const SWITCH: &[&str] = &["false", "true"];

/// The properties with their own names on the page, and their values if the user can only select.
const NAMES: [(&str, &str, &[&str]); 25] = [
    ("machine.architecture", "Architecture", &["S/370", "ESA/390", "z/Arch"]),
    ("machine.cpus", "CPUs", &[]),
    ("machine.max_cpus", "Largest number of CPUs", &[]),
    ("machine.main_storage", "Main storage", &[]),
    ("machine.expanded_storage", "Expanded storage", &[]),
    ("machine.model", "CPU type", &[]),
    ("machine.serial", "Serial number", &[]),
    ("machine.version", "Version code", &[]),
    ("machine.always_has_version", "Always show the version", SWITCH),
    ("machine.manufacturer", "Manufacturer", &[]),
    ("machine.model_name", "Model", &[]),
    ("machine.plant", "Plant", &[]),
    ("machine.partition", "Partition number", &[]),
    ("machine.partition_name", "Partition name", &[]),
    ("machine.load_parameter", "Load parameter", &[]),
    ("machine.code_page", "Code pages", &[]),
    ("machine.legacy_sense_id", "Old devices accept SENSE ID", SWITCH),
    ("clock.epoch", "First year", &["1900", "1960"]),
    ("clock.year_offset", "Years to add", &[]),
    ("clock.time_zone", "Time zone", &[]),
    ("console.port", "Port", &[]),
    ("console.address", "Address", &[]),
    ("console.logo", "File with the first screen", &[]),
    ("sharing.port", "Port", &[]),
    ("sharing.address", "Address", &[]),
];

/// The page with the properties of the machine.
#[derive(Default)]
pub struct Configuration {
    /// The texts that the user changed, by the name of the property.
    changes: BTreeMap<String, String>,
    task: Task,
}

impl Configuration {
    /// Returns the text of a property: the new one or the one of the emulator.
    ///
    /// - `machine`: the machine.
    /// - `property`: the name of the property.
    fn value(&self, machine: &Machine, property: &str) -> String {
        let change = self.changes.get(property).cloned();
        change.or_else(|| machine.property(property)).unwrap_or_default()
    }

    /// Returns the commands that make the changes, or the reason why this is not possible.
    ///
    /// - `machine`: the machine.
    fn requests(&self, machine: &Machine) -> Result<Vec<Request>, String> {
        let mut commands: Vec<&str> = Vec::new();
        for rule in machine.rules.iter().filter(|rule| self.changes.contains_key(&rule.property)) {
            if !commands.contains(&rule.command.as_str()) {
                commands.push(&rule.command);
            }
        }
        commands
            .into_iter()
            .map(|command| {
                let value = |property: &str| self.value(machine, property);
                let text = match command {
                    "cpuverid" => match value("machine.always_has_version").as_str() {
                        "true" => format!("{} force", value("machine.version")),
                        _ => value("machine.version"),
                    },
                    "cnslport" => address(&value("console.address"), &value("console.port")),
                    "shrdport" => address(&value("sharing.address"), &value("sharing.port")),
                    _ => {
                        let mut rules = machine.rules.iter();
                        let rule = rules.find(|rule| rule.command == command);
                        match value(&rule.expect("it has a rule").property).as_str() {
                            "true" => "on".into(),
                            "false" => "off".into(),
                            text => quoted(text),
                        }
                    }
                };
                match text.trim() {
                    "" | "force" => Err(format!("The command {command} needs a value.")),
                    _ => Ok(Request::Command { line: format!("{command} {text}") }),
                }
            })
            .collect()
    }

    /// Shows the tasks after a change.
    ///
    /// - `ui`: the page.
    /// - `scope`: the machine and the host.
    fn show_tasks(&mut self, ui: &mut Ui, scope: &mut Scope) {
        let must_stop = |rule: &PropertyRule| {
            rule.needs_stopped_cpus && self.changes.contains_key(&rule.property)
        };
        let is_stopped = scope.machine.cpus.iter().all(|cpu| cpu.state == CpuState::Stopped);
        let needs_stop = !is_stopped && scope.machine.rules.iter().any(must_stop);
        let title = match self.changes.len() {
            1 => "You changed 1 property".to_owned(),
            count => format!("You changed {count} properties"),
        };
        parts::pane(ui, parts::bold(title, 16.0), |ui| {
            self.task.show_error(ui);
            if needs_stop {
                ui.label("This change needs stopped CPUs. Shut down the operating system first, and then stop the CPUs.");
            }
            self.task.show_save(ui, scope);
            ui.horizontal(|ui| {
                if needs_stop {
                    if parts::button(ui, "Stop CPUs", Look::Danger).clicked() {
                        scope.machine.command("stopall");
                    }
                } else {
                    let is_ready = !self.task.is_active();
                    let button = ui.add_enabled_ui(is_ready, |ui| {
                        parts::button(ui, "Change the machine", Look::Main)
                    });
                    if button.inner.clicked() {
                        let requests = self.requests(scope.machine);
                        self.task.start(scope, requests);
                    }
                }
                if parts::button(ui, "Discard", Look::Normal).clicked() {
                    self.changes.clear();
                }
            });
        });
    }

    /// Shows the properties of a section.
    ///
    /// - `ui`: the page.
    /// - `machine`: the machine.
    /// - `section`: the section in the configuration file.
    /// - `name`: the name of the section on the page.
    fn show_section(&mut self, ui: &mut Ui, machine: &Machine, section: &str, name: &str) {
        let is_here = |rule: &&PropertyRule| {
            rule.property.split_once('.').is_some_and(|(first, _)| first == section)
        };
        let mut rules: Vec<_> = machine.rules.iter().filter(is_here).collect();
        if rules.is_empty() {
            return;
        }
        // The page has its own sequence. Properties of a newer emulator are at the end.
        let position = |rule: &&PropertyRule| NAMES.iter().position(|one| one.0 == rule.property);
        rules.sort_by_key(|rule| position(rule).unwrap_or(NAMES.len()));
        ui.label(parts::bold(name, 16.0));
        let count = (ui.available_width() / WIDTH).floor().max(1.0) as usize;
        for row in rules.chunks(count) {
            ui.columns(count, |columns| {
                for (ui, rule) in columns.iter_mut().zip(row) {
                    self.show_property(ui, machine, &rule.property);
                }
            });
        }
        ui.add_space(10.0);
    }

    /// Shows the field for a property.
    ///
    /// - `ui`: the column.
    /// - `machine`: the machine.
    /// - `property`: the name of the property.
    fn show_property(&mut self, ui: &mut Ui, machine: &Machine, property: &str) {
        let found = NAMES.iter().find(|one| one.0 == property);
        let raw = property.rsplit('.').next().unwrap_or_default().replace('_', " ");
        let (label, choices) = found.map_or((raw.as_str(), &[][..]), |one| (one.1, one.2));
        let old = machine.property(property).unwrap_or_default();
        let mut value = self.value(machine, property);
        if choices.is_empty() {
            let width = ui.available_width();
            parts::named_field(ui, &mut value, label, width);
        } else {
            let shown = |choice: &str| match choice {
                "true" => "Yes".to_owned(),
                "false" => "No".to_owned(),
                other => other.to_owned(),
            };
            // A property without a value has one more choice, which is the usual value.
            let mut texts: Vec<_> = choices.iter().map(|choice| shown(choice)).collect();
            let index = choices.iter().position(|choice| *choice == value);
            let mut selected = index.unwrap_or(choices.len());
            if index.is_none() {
                texts.push("Usual value".into());
            }
            parts::named_choice(ui, label, &mut selected, &texts);
            if let Some(choice) = choices.get(selected) {
                value = (*choice).to_owned();
            }
        }
        if value == old {
            self.changes.remove(property);
        } else {
            self.changes.insert(property.to_owned(), value);
        }
    }
}

impl Page for Configuration {
    fn show(&mut self, ui: &mut Ui, scope: &mut Scope, path: Path) {
        if self.task.update(scope) {
            self.changes.clear();
        }
        if !self.changes.is_empty() {
            self.show_tasks(ui, scope);
        }
        parts::body(ui, |ui| {
            path(ui, scope);
            ui.add_space(8.0);
            if scope.machine.rules.is_empty() {
                ui.label("This version of the emulator cannot tell its properties.");
                return;
            }
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.set_width(ui.available_width() - 12.0);
                ui.spacing_mut().item_spacing = vec2(16.0, 12.0);
                let text = "An empty field has the usual value of the emulator.";
                ui.label(RichText::new(text).color(Theme::of(ui).muted));
                for (section, name) in SECTIONS {
                    self.show_section(ui, scope.machine, section, name);
                }
            });
        });
    }
}

/// Returns the address and the port in one text.
///
/// - `address`: the address. It can be empty.
/// - `port`: the port.
fn address(address: &str, port: &str) -> String {
    let (address, port) = (address.trim(), port.trim());
    match (address, port) {
        (_, "") | ("", _) => port.to_owned(),
        _ => format!("{address}:{port}"),
    }
}
