// SPDX-License-Identifier: AGPL-3.0-only
//! The state and the speed of a CPU.

use gui_protocol::Cpu as Report;
use web_time::Instant;

/// What a CPU does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuState {
    /// The CPU is stopped.
    Stopped,
    /// The CPU does instructions.
    Running,
    /// The CPU waits for an interruption.
    Waiting,
    /// The CPU waits, and no interruption can end this.
    Halted,
}

impl CpuState {
    /// Finds the state of a CPU.
    ///
    /// - `report`: the data of the emulator.
    fn of(report: &Report) -> Self {
        // Bits of the PSW, in its first two bytes. All architectures use them.
        const WAIT: u16 = 0x0002;
        const EXTENDED_CONTROL: u16 = 0x0008;
        const INPUT_OUTPUT_AND_EXTERNAL: u16 = 0x0300;
        const CHANNELS_AND_EXTERNAL: u16 = 0xFF00;

        let psw = report.psw.get(..4).and_then(|digits| u16::from_str_radix(digits, 16).ok());
        let Some(psw) = psw.filter(|_| report.started) else { return Self::Stopped };
        // Only System/370 has the basic control mode, with one bit for each channel.
        let is_basic = report.architecture == "S/370" && psw & EXTENDED_CONTROL == 0;
        let interruptions =
            if is_basic { CHANNELS_AND_EXTERNAL } else { INPUT_OUTPUT_AND_EXTERNAL };
        match psw {
            _ if psw & WAIT == 0 => Self::Running,
            _ if psw & interruptions == 0 => Self::Halted,
            _ => Self::Waiting,
        }
    }
}

/// A CPU of the machine.
#[derive(Clone, Debug, PartialEq)]
pub struct Cpu {
    /// The address.
    pub number: u16,
    /// The architecture, such as `S/370`.
    pub architecture: String,
    /// What the CPU does.
    pub state: CpuState,
    /// The PSW as hexadecimal digits.
    pub psw: String,
    /// The speed in million instructions each second.
    pub mips: f64,
    instructions: u64,
    time: Instant,
}

impl Cpu {
    /// Makes a CPU from the data of the emulator.
    ///
    /// - `report`: the data.
    /// - `before`: the same CPU at an earlier time. It gives the speed.
    /// - `now`: the time of the data.
    pub(crate) fn new(report: Report, before: Option<&Self>, now: Instant) -> Self {
        let mips = before.map_or(0.0, |before| {
            let seconds = now.saturating_duration_since(before.time).as_secs_f64();
            // The number becomes smaller if the machine starts again.
            let count = report.instructions.saturating_sub(before.instructions);
            if seconds > 0.0 { count as f64 / seconds / 1e6 } else { before.mips }
        });
        Self {
            number: report.cpu,
            state: CpuState::of(&report),
            architecture: report.architecture,
            psw: report.psw,
            mips,
            instructions: report.instructions,
            time: now,
        }
    }

    /// Returns the PSW in groups of eight digits.
    pub fn psw_groups(&self) -> String {
        let digits: Vec<char> = self.psw.chars().collect();
        digits.chunks(8).map(String::from_iter).collect::<Vec<_>>().join(" ")
    }

    /// Returns the last digits of the PSW, which tell the reason for a halt. Operating systems
    /// call it the wait code.
    pub fn wait_code(&self) -> String {
        let code = self.psw.get(self.psw.len().saturating_sub(6)..).unwrap_or_default();
        let code = code.trim_start_matches('0');
        if code.is_empty() { "0".into() } else { code.into() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use web_time::Duration;

    /// Makes the data of a started CPU. `psw`: its PSW. `instructions`: their number.
    fn report(architecture: &str, psw: &str, instructions: u64) -> Report {
        let architecture = architecture.into();
        Report { cpu: 0, architecture, started: true, instructions, psw: psw.into() }
    }

    #[test]
    fn the_psw_gives_the_state() {
        for (architecture, psw, state) in [
            ("S/370", "077D100000A12F48", CpuState::Running),
            ("S/370", "070E000000000000", CpuState::Waiting),
            ("S/370", "000A000000000AAA", CpuState::Halted),
            // In the basic control mode, only the mask of channel 1 is on.
            ("S/370", "4002000000000000", CpuState::Waiting),
            ("S/370", "0002000000000000", CpuState::Halted),
            ("z/Arch", "07020001800000000000000000000000", CpuState::Waiting),
            ("z/Arch", "00020001800000000000000000000FFF", CpuState::Halted),
        ] {
            assert_eq!(CpuState::of(&report(architecture, psw, 0)), state, "{architecture} {psw}");
        }
        let stopped = Report { started: false, ..report("S/370", "000A000000000AAA", 0) };
        assert_eq!(CpuState::of(&stopped), CpuState::Stopped);
    }

    #[test]
    fn two_reports_give_the_speed() {
        let start = Instant::now();
        let later = start + Duration::from_secs(2);
        let first = Cpu::new(report("S/370", "077D100000A12F48", 1_000_000), None, start);
        assert_eq!(first.mips, 0.0);
        let second = Cpu::new(report("S/370", "077D1000", 81_000_000), Some(&first), later);
        assert!((second.mips - 40.0).abs() < 1e-9);
        let again =
            Cpu::new(report("S/370", "077D1000", 5), Some(&second), later + Duration::from_secs(1));
        assert_eq!(again.mips, 0.0);
    }

    #[test]
    fn a_psw_has_a_readable_form() {
        let cpu = Cpu::new(report("S/370", "000A000000000AAA", 0), None, Instant::now());
        assert_eq!(cpu.psw_groups(), "000A0000 00000AAA");
        assert_eq!(cpu.wait_code(), "AAA");
        let cpu = Cpu::new(report("S/370", "", 0), None, Instant::now());
        assert_eq!((cpu.psw_groups().as_str(), cpu.wait_code().as_str()), ("", "0"));
    }
}
