// SPDX-License-Identifier: AGPL-3.0-only
//! The page with the CPUs and the registers of the selected one.

use super::{Page, Path, Place};
use crate::icon::Icon;
use crate::parts::{self, Look, Table};
use crate::session::{Destination, Scope};
use crate::theme::Theme;
use egui::{Grid, RichText, Ui, vec2};
use gui_model::{Cpu, CpuState, Machine};

/// The registers that the page shows.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Set {
    #[default]
    General,
    Control,
    Access,
    Float,
}

/// The page with the CPUs.
#[derive(Default)]
pub struct Processors {
    /// The address of the CPU that the user selected.
    selected: Option<u16>,
    /// The address of the CPU that the page shows.
    shown: Option<u16>,
    set: Set,
}

impl Page for Processors {
    fn registers(&self) -> Option<u16> {
        self.shown
    }

    fn show(&mut self, ui: &mut Ui, scope: &mut Scope, path: Path) {
        let cpus = &scope.machine.cpus;
        let halted = scope.machine.halted_cpu().map(|cpu| cpu.number);
        // Without a selection, the halted CPU is the most interesting one.
        let wanted = self.selected.or(halted);
        let index = cpus.iter().position(|cpu| Some(cpu.number) == wanted).unwrap_or(0);
        let cpu = cpus.get(index).cloned();
        self.shown = cpu.as_ref().map(|cpu| cpu.number);
        if let Some(cpu) = &cpu {
            show_tasks(ui, scope, cpu);
        }
        parts::body(ui, |ui| {
            path(ui, scope);
            let cpus = &scope.machine.cpus;
            let names: Vec<_> = cpus.iter().map(|cpu| format!("CPU {:02X}", cpu.number)).collect();
            let columns = [
                ("Processor", 18.0),
                ("Status", 24.0),
                ("Speed", 13.0),
                ("Architecture", 15.0),
                ("PSW", 30.0),
            ];
            let table = Table { columns: &columns, rows: &names, selected: Some(index) };
            let height = ui.available_height() / 2.0;
            let clicked = table
                .show(ui, height, |ui, row, column| show_cell(ui, &cpus[row], &names[row], column));
            if let Some(row) = clicked {
                self.selected = Some(cpus[row].number);
            }
            if let Some(cpu) = &cpu {
                ui.add_space(14.0);
                self.show_registers(ui, scope.machine, cpu);
            }
        });
    }
}

impl Processors {
    /// Shows the registers of a CPU.
    ///
    /// - `ui`: the page.
    /// - `machine`: the machine.
    /// - `cpu`: the CPU.
    fn show_registers(&mut self, ui: &mut Ui, machine: &Machine, cpu: &Cpu) {
        let theme = Theme::of(ui);
        if cpu.state == CpuState::Halted {
            ui.label(
                parts::bold(format!("CPU {:02X} cannot continue", cpu.number), 18.0)
                    .color(theme.error),
            );
            ui.label(format!(
                "The operating system stopped itself with wait code {}.",
                cpu.wait_code()
            ));
        }
        let sets = [
            (Set::General, "General registers"),
            (Set::Control, "Control registers"),
            (Set::Access, "Access registers"),
            (Set::Float, "Floating-point registers"),
        ];
        parts::choose(ui, &mut self.set, &sets);
        let Some((_, registers)) =
            machine.registers.as_ref().filter(|(number, _)| *number == cpu.number)
        else {
            return;
        };
        let values = match self.set {
            Set::General => &registers.general,
            Set::Control => &registers.control,
            Set::Access => &registers.access,
            Set::Float => &registers.float,
        };
        Grid::new("registers").spacing(vec2(36.0, 9.0)).show(ui, |ui| {
            for (number, value) in values.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{number:>2}")).monospace().color(theme.muted));
                    ui.label(RichText::new(value).monospace());
                });
                if number % 4 == 3 {
                    ui.end_row();
                }
            }
        });
    }
}

/// Shows the tasks for a CPU.
///
/// - `ui`: the page.
/// - `scope`: the machine and the host.
/// - `cpu`: the CPU.
fn show_tasks(ui: &mut Ui, scope: &mut Scope, cpu: &Cpu) {
    let number = cpu.number;
    parts::pane(ui, parts::bold(format!("Tasks for CPU {number:02X}"), 16.0), |ui| {
        ui.horizontal(|ui| {
            let is_halted = cpu.state == CpuState::Halted;
            let look = if is_halted { Look::Main } else { Look::Normal };
            if is_halted && parts::button(ui, "Load again", look).clicked() {
                scope.next = Some(Destination::Home(Place::Load));
            }
            let (text, command) = match cpu.state {
                CpuState::Stopped => ("Start", "start"),
                _ => ("Stop", "stop"),
            };
            if parts::button(ui, text, Look::Normal).clicked() {
                scope.machine.command(&format!("cpu {number:X} {command}"));
            }
            if parts::button(ui, "Restart", Look::Normal).clicked() {
                scope.machine.command(&format!("cpu {number:X} restart"));
            }
            if parts::button(ui, "Save status", Look::Normal).clicked() {
                // The emulator saves the status only of a stopped CPU.
                scope.machine.command(&format!("cpu {number:X} stop"));
                scope.machine.command(&format!("cpu {number:X} store"));
            }
        });
    });
}

/// Shows a cell of the table.
///
/// - `ui`: the cell.
/// - `cpu`: the CPU of the row.
/// - `name`: its name.
/// - `column`: the index of the column.
fn show_cell(ui: &mut Ui, cpu: &Cpu, name: &str, column: usize) {
    match column {
        0 => {
            Icon::Cpu.show(ui, 19.0, Theme::of(ui).text);
            ui.label(name);
        }
        1 => {
            let (icon, text) = match cpu.state {
                CpuState::Stopped => (Icon::Off, "Stopped"),
                CpuState::Running => (Icon::Good, "Running"),
                CpuState::Waiting => (Icon::Off, "Waits for work"),
                CpuState::Halted => (Icon::Bad, "Cannot continue"),
            };
            parts::state(ui, icon, text);
        }
        2 => _ = ui.label(format!("{:.1} MIPS", cpu.mips)),
        3 => _ = ui.label(&cpu.architecture),
        _ => _ = ui.label(RichText::new(cpu.psw_groups()).monospace()),
    }
}
