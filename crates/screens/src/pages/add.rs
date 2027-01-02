// SPDX-License-Identifier: AGPL-3.0-only
//! The page that adds a device to the machine.

use super::{Group, Page, Path, Place};
use crate::file_field::FileField;
use crate::icon::Icon;
use crate::parts::{self, Look};
use crate::session::{Destination, Scope};
use crate::task::Task;
use crate::theme::Theme;
use egui::{FontId, RichText};
use egui::{Role, ScrollArea, Stroke, StrokeKind, Ui, pos2, vec2};
use gui_model::{DeviceKind, Machine, quoted};
use gui_protocol::Request;

/// The file that a device uses.
#[derive(Clone, Copy, PartialEq, Eq)]
enum File {
    /// The device has no file.
    None,
    /// A disk always has a file.
    Disk,
    /// A drive can have a tape.
    Tape,
    /// A reader can have cards.
    Cards,
    /// A printer or a punch writes a file with this extension of its name.
    Output(&'static str),
}

/// A kind of device that the user can add.
struct Kind {
    kind: DeviceKind,
    group: Group,
    /// The number that the page suggests, if no other device has it.
    number: u16,
    /// The types, and a short description of each one.
    models: &'static [(&'static str, &'static str)],
    file: File,
    /// The name and the hint of the field for the arguments.
    arguments: (&'static str, &'static str),
}

/// The name of the field for the arguments of most devices.
const MORE: &str = "More arguments (optional)";

/// The kinds of devices, in the sequence of the page.
const KINDS: [Kind; 8] = [
    Kind {
        kind: DeviceKind::Disk,
        group: Group::Disks,
        number: 0x190,
        models: &[
            ("3390-3", "2.8 GB"),
            ("3390-9", "8.5 GB"),
            ("3390-1", "950 MB"),
            ("3380-K", "1.9 GB"),
            ("3380-A", "630 MB"),
            ("3375", "410 MB"),
            ("3350", "320 MB"),
            ("3340-70", "70 MB"),
            ("3330-11", "200 MB"),
            ("3330", "100 MB"),
            ("2314", "29 MB"),
            ("2311", "7 MB"),
            ("9345-2", "1.5 GB"),
            ("9336", "860 MB, blocks"),
            ("3370", "290 MB, blocks"),
            ("3310", "65 MB, blocks"),
        ],
        file: File::Disk,
        arguments: (MORE, "Example: readonly"),
    },
    Kind {
        kind: DeviceKind::Tape,
        group: Group::Tapes,
        number: 0x480,
        models: &[
            ("3420", "reels"),
            ("3480", "cartridges"),
            ("3490", "cartridges"),
            ("3590", "cartridges"),
        ],
        file: File::Tape,
        arguments: (MORE, "Example: readonly=1"),
    },
    Kind {
        kind: DeviceKind::Reader,
        group: Group::Cards,
        number: 0x00C,
        models: &[("3505", ""), ("2501", ""), ("1442", "")],
        file: File::Cards,
        arguments: (MORE, "Example: ascii eof"),
    },
    Kind {
        kind: DeviceKind::Punch,
        group: Group::Cards,
        number: 0x00D,
        models: &[("3525", "")],
        file: File::Output("punch"),
        arguments: (MORE, "Example: ascii"),
    },
    Kind {
        kind: DeviceKind::Printer,
        group: Group::Cards,
        number: 0x00E,
        models: &[("1403", ""), ("3203", ""), ("3211", "")],
        file: File::Output("printer"),
        arguments: (MORE, "Example: append"),
    },
    Kind {
        kind: DeviceKind::Console,
        group: Group::Consoles,
        number: 0x009,
        models: &[("3215-C", ""), ("1052-C", "")],
        file: File::None,
        arguments: (MORE, "Example: noprompt"),
    },
    Kind {
        kind: DeviceKind::Terminal,
        group: Group::Terminals,
        number: 0x0C0,
        models: &[("3270", "display"), ("3287", "printer")],
        file: File::None,
        arguments: ("Group and address of the client (optional)", "Example: TSO 192.168.1.20"),
    },
    Kind {
        kind: DeviceKind::Network,
        group: Group::Networks,
        number: 0xE20,
        models: &[
            ("CTCI", "IP packets"),
            ("LCS", "Ethernet, older systems"),
            ("OSA", "Ethernet, newer systems"),
        ],
        file: File::None,
        arguments: ("", ""),
    },
];

/// The source of a disk or of a tape.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    /// A file that is there.
    Old,
    /// A new file.
    New,
    /// The drive stays empty.
    Nothing,
}

/// The page that adds a device to the machine.
pub struct AddDevice {
    /// The index of the kind.
    kind: usize,
    number: String,
    /// The index of the type.
    model: usize,
    source: Source,
    file: FileField,
    volume: String,
    arguments: String,
    task: Task,
}

impl AddDevice {
    /// Makes the page.
    pub fn new() -> Self {
        Self {
            kind: usize::MAX,
            number: String::new(),
            model: 0,
            source: Source::New,
            file: FileField::default(),
            volume: String::new(),
            arguments: String::new(),
            task: Task::default(),
        }
    }

    /// Selects a kind of device, and suggests its number and its type.
    ///
    /// - `index`: the index of the kind.
    /// - `machine`: the machine.
    fn select(&mut self, index: usize, machine: &Machine) {
        let kind = &KINDS[index];
        *self = Self {
            kind: index,
            number: format!("{:03X}", free_number(machine, kind.number)),
            source: if kind.file == File::Tape { Source::Nothing } else { Source::New },
            task: std::mem::take(&mut self.task),
            ..Self::new()
        };
        // The older operating systems do not know the newer disks.
        let is_old = machine.cpus.first().is_some_and(|cpu| cpu.architecture == "S/370");
        if kind.file == File::Disk && is_old {
            self.model = kind.models.iter().position(|model| model.0 == "3350").unwrap_or(0);
        }
    }

    /// Returns the type of a disk with its size, or the type of a different device.
    fn model(&self) -> &'static str {
        KINDS[self.kind].models[self.model].0
    }

    /// Returns the number of the device.
    fn number(&self) -> Result<u16, String> {
        u16::from_str_radix(self.number.trim(), 16)
            .map_err(|_| "Type a device number with 1 to 4 hexadecimal digits, such as 190.".into())
    }

    /// Returns the name of the file. If the field is empty, this is the name for a new file.
    ///
    /// - `number`: the number of the device.
    fn file(&self, number: u16) -> String {
        let name = self.file.path.trim();
        if !name.is_empty() {
            return name.to_owned();
        }
        match (KINDS[self.kind].file, self.source) {
            (File::Disk, Source::New) => format!("disk-{number:03X}.cckd"),
            (File::Tape, Source::New) => format!("tape-{number:03X}.het"),
            (File::Output(name), _) => format!("{name}-{number:03X}.txt"),
            _ => String::new(),
        }
    }

    /// Returns the command that adds the device.
    ///
    /// - `number`: the number of the device.
    fn command(&self, number: u16) -> String {
        // The type of a disk in a command has no size.
        let model = match KINDS[self.kind].file {
            File::Disk => self.model().split('-').next().unwrap_or_default(),
            _ => self.model(),
        };
        // A network adapter has some devices.
        let count = match model {
            "CTCI" | "LCS" => ".2",
            "OSA" => ".3",
            _ => "",
        };
        let file = self.file(number);
        let arguments = [quoted(&file), self.arguments.trim().to_owned()];
        let arguments = arguments.iter().filter(|text| !text.is_empty());
        arguments.fold(format!("attach {number:03X}{count} {model}"), |line, text| {
            format!("{line} {text}")
        })
    }

    /// Returns the requests that add the device, or the reason why this is not possible.
    fn requests(&self) -> Result<Vec<Request>, String> {
        let number = self.number()?;
        let file = self.file(number);
        let volume = self.volume.trim().to_uppercase();
        let (has_file, is_new) = match KINDS[self.kind].file {
            File::Disk | File::Tape => (self.source != Source::Nothing, self.source == Source::New),
            _ => (false, false),
        };
        if has_file && file.is_empty() {
            return Err("Type the name of the file.".into());
        }
        let mut requests = Vec::new();
        if is_new {
            requests.push(match KINDS[self.kind].file {
                File::Disk => {
                    Request::CreateDisk { file, kind: self.model().into(), volume, compress: true }
                }
                _ => Request::CreateTape { file, name: volume },
            });
        }
        requests.push(Request::Command { line: self.command(number) });
        Ok(requests)
    }

    /// Shows the kinds of devices at the left.
    ///
    /// - `ui`: the column.
    /// - `machine`: the machine.
    fn show_kinds(&mut self, ui: &mut Ui, machine: &Machine) {
        let theme = Theme::of(ui);
        ui.spacing_mut().item_spacing.y = 8.0;
        for (index, kind) in KINDS.iter().enumerate() {
            let is_selected = index == self.kind;
            let name = kind.kind.name();
            let size = vec2(ui.available_width(), 44.0);
            let row = parts::clickable(
                ui,
                size,
                Role::RadioButton,
                is_selected,
                name,
                |ui, rect, response| {
                    let fill = if response.hovered() { theme.surface } else { theme.background };
                    let (edge, font) = match is_selected {
                        true => (Stroke::new(2.0, theme.text), crate::theme::Font::Bold.size(15.0)),
                        false => (Stroke::new(1.0, theme.border), FontId::proportional(15.0)),
                    };
                    ui.painter().rect(rect, 4.0, fill, edge, StrokeKind::Inside);
                    let center = pos2(rect.left() + 25.0, rect.center().y);
                    let square = egui::Rect::from_center_size(center, vec2(19.0, 19.0));
                    Icon::of(kind.kind).paint(ui.painter(), square, theme.text);
                    let left = pos2(rect.left() + 46.0, rect.center().y);
                    ui.painter().text(left, egui::Align2::LEFT_CENTER, name, font, theme.text);
                },
            );
            if row.clicked() && !is_selected {
                self.select(index, machine);
            }
        }
    }

    /// Shows the fields for the selected kind.
    ///
    /// - `ui`: the column.
    /// - `scope`: the machine and the host.
    fn show_fields(&mut self, ui: &mut Ui, scope: &mut Scope) {
        let kind = &KINDS[self.kind];
        ui.spacing_mut().item_spacing = vec2(10.0, 14.0);
        parts::pair(ui, |left, right| {
            let width = left.available_width();
            parts::named_field(left, &mut self.number, "Device number", width);
            let names: Vec<_> = kind
                .models
                .iter()
                .map(|(model, about)| match *about {
                    "" => (*model).to_owned(),
                    _ => format!("{model} ({about})"),
                })
                .collect();
            parts::named_choice(right, "Type", &mut self.model, &names);
        });
        match kind.file {
            File::None => {}
            File::Disk => {
                let choices =
                    [(Source::New, "Make an empty disk"), (Source::Old, "Use a file that exists")];
                parts::choose(ui, &mut self.source, &choices);
                self.show_file(ui, scope, "Disk file", "Volume name (optional)");
            }
            File::Tape => {
                let choices = [
                    (Source::Nothing, "Leave the drive empty"),
                    (Source::New, "Make an empty tape"),
                    (Source::Old, "Use a file that exists"),
                ];
                parts::choose(ui, &mut self.source, &choices);
                if self.source != Source::Nothing {
                    self.show_file(ui, scope, "Tape file", "Volume name (optional)");
                }
            }
            File::Cards => self.show_file(ui, scope, "File with cards (optional)", ""),
            File::Output(_) => self.show_file(ui, scope, "Output file", ""),
        }
        let (label, hint) = match self.model() {
            "CTCI" => (
                "Address of the system, and address of this computer",
                "Example: 192.168.200.2 192.168.200.1",
            ),
            "LCS" => ("Address of the system (optional)", "Example: 192.168.200.2"),
            "OSA" => ("Address of this computer (optional)", "Example: ipaddr 10.99.0.1/24"),
            _ => kind.arguments,
        };
        let width = ui.available_width();
        parts::named_field(ui, &mut self.arguments, label, width);
        ui.label(RichText::new(hint).size(14.0).color(Theme::of(ui).muted));
        self.task.show_save(ui, scope);
    }

    /// Shows the field for the file, and the field for the volume of a new file.
    ///
    /// - `ui`: the column.
    /// - `scope`: the machine and the host.
    /// - `label`: the name of the field for the file.
    /// - `volume`: the name of the field for the volume.
    fn show_file(&mut self, ui: &mut Ui, scope: &mut Scope, label: &str, volume: &str) {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(parts::bold(label, 14.0));
            let suggestion = self.number().map(|number| self.file(number)).unwrap_or_default();
            let makes_file = matches!(KINDS[self.kind].file, File::Disk | File::Tape)
                && self.source == Source::New;
            if makes_file {
                // The window of the host shows only files that exist.
                let width = ui.available_width();
                parts::field_with_hint(ui, &mut self.file.path, label, &suggestion, width);
            } else {
                ui.horizontal(|ui| {
                    self.file.show_with_hint(ui, scope.host, label, &suggestion, &[]);
                });
            }
        });
        if !volume.is_empty() && self.source == Source::New {
            parts::named_field(ui, &mut self.volume, volume, 200.0);
        }
    }
}

impl Page for AddDevice {
    fn show(&mut self, ui: &mut Ui, scope: &mut Scope, path: Path) {
        if self.kind == usize::MAX {
            if scope.machine.cpus.is_empty() {
                // The suggestions depend on the answers of the emulator.
                return parts::body(ui, |ui| path(ui, scope));
            }
            self.select(0, scope.machine);
        }
        let kind = &KINDS[self.kind];
        if self.task.update(scope) {
            scope.next = Some(Destination::Home(Place::Devices(kind.group)));
        }
        let name = kind.kind.name();
        let title = format!("{name} {}", self.number.trim().to_uppercase());
        parts::pane(ui, parts::bold(title, 16.0), |ui| {
            self.task.show_error(ui);
            ui.label("The operating system can use only the device numbers that are in its own configuration.");
            ui.horizontal(|ui| {
                let text = format!("Add {}", name.to_lowercase());
                let is_ready = !self.task.is_active();
                let button = ui.add_enabled_ui(is_ready, |ui| parts::button(ui, &text, Look::Main));
                if button.inner.clicked() {
                    self.task.start(scope, self.requests());
                }
                if parts::button(ui, "Cancel", Look::Normal).clicked() {
                    scope.next = Some(Destination::Home(Place::Devices(Group::All)));
                }
                if let Ok(number) = self.number() {
                    let command = RichText::new(self.command(number)).monospace();
                    let command = command.color(Theme::of(ui).muted);
                    ui.add(egui::Label::new(command).truncate());
                }
            });
        });
        parts::body(ui, |ui| {
            path(ui, scope);
            ui.add_space(8.0);
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 32.0;
                    ui.allocate_ui(vec2(220.0, 0.0), |ui| {
                        ui.vertical(|ui| self.show_kinds(ui, scope.machine));
                    });
                    ui.vertical(|ui| {
                        // The scroll bar must not hide the edges of the fields.
                        ui.set_width(ui.available_width() - 12.0);
                        self.show_fields(ui, scope);
                    });
                });
            });
        });
    }
}

/// Returns the first number that no device has.
///
/// - `machine`: the machine.
/// - `first`: the smallest number.
fn free_number(machine: &Machine, first: u16) -> u16 {
    let is_used = |number: &u16| {
        machine.devices.iter().any(|device| {
            let digits = device.address.rsplit(':').next().unwrap_or_default();
            u16::from_str_radix(digits, 16) == Ok(*number)
        })
    };
    (first..=u16::MAX).find(|number| !is_used(number)).unwrap_or(first)
}
