// SPDX-License-Identifier: AGPL-3.0-only
//! The devices of a machine.

use gui_protocol::Device as Report;

/// The groups of devices in the tree of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeviceKind {
    /// A disk.
    Disk,
    /// A tape drive.
    Tape,
    /// A card reader.
    Reader,
    /// A card punch.
    Punch,
    /// A printer.
    Printer,
    /// A typewriter console.
    Console,
    /// A 3270 terminal.
    Terminal,
    /// A network adapter or a communication line.
    Network,
    /// A different device.
    Other,
}

impl DeviceKind {
    /// Finds the kind of a device.
    ///
    /// - `class`: the class that the emulator gives.
    fn of(class: &str) -> Self {
        match class {
            "DASD" => Self::Disk,
            "TAPE" => Self::Tape,
            "RDR" => Self::Reader,
            "PCH" | "PUN" => Self::Punch,
            "PRT" => Self::Printer,
            "CON" => Self::Console,
            "DSP" => Self::Terminal,
            "CTCA" | "LINE" | "OSA" | "QETH" | "COMM" => Self::Network,
            _ => Self::Other,
        }
    }

    /// Returns the name of one device.
    pub fn name(self) -> &'static str {
        match self {
            Self::Disk => "Disk",
            Self::Tape => "Tape drive",
            Self::Reader => "Card reader",
            Self::Punch => "Card punch",
            Self::Printer => "Printer",
            Self::Console => "Console",
            Self::Terminal => "Terminal",
            Self::Network => "Network adapter",
            Self::Other => "Other device",
        }
    }

    /// Returns true if the description of the device starts with the name of a file.
    fn has_file(self) -> bool {
        matches!(self, Self::Disk | Self::Tape | Self::Reader | Self::Punch | Self::Printer)
    }
}

/// The state of a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceStatus {
    /// Programs can use the device.
    Ready,
    /// The drive or the reader contains nothing.
    Empty,
    /// A person uses the terminal.
    Connected,
    /// Nobody uses the terminal.
    Free,
}

/// A device of the machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    /// The channel set and the number, such as `0:0480`.
    pub address: String,
    /// The kind.
    pub kind: DeviceKind,
    /// The type, such as `3420`.
    pub model: String,
    /// The state.
    pub status: DeviceStatus,
    /// The file, or the address of the person at the terminal. It can be empty.
    pub source: String,
    /// True if the lines of this console come as events.
    pub is_window_console: bool,
}

impl Device {
    /// Makes a device from the data of the emulator.
    ///
    /// - `report`: the data.
    pub(crate) fn new(report: Report) -> Self {
        let kind = DeviceKind::of(&report.class);
        let description = report.description.trim();
        // The options and the state come after the file, in brackets.
        let source = if kind.has_file() {
            description.split(" [").next().unwrap_or_default()
        } else {
            description
        };
        let source = if source == "*" { "" } else { source.trim_matches('"') };
        let status = match (kind, source.is_empty()) {
            (DeviceKind::Terminal, true) => DeviceStatus::Free,
            (DeviceKind::Terminal, false) => DeviceStatus::Connected,
            (DeviceKind::Tape | DeviceKind::Reader, true) => DeviceStatus::Empty,
            _ => DeviceStatus::Ready,
        };
        Self {
            kind,
            status,
            source: if kind == DeviceKind::Console { String::new() } else { source.to_owned() },
            address: report.device,
            model: report.kind,
            is_window_console: report.console,
        }
    }

    /// Returns the number as operators write it, such as `480`.
    pub fn number(&self) -> &str {
        short_number(&self.address)
    }
}

/// Returns a device number without the channel set 0 and without the first zero.
///
/// - `address`: the complete number, such as `0:0480`.
pub fn short_number(address: &str) -> &str {
    let number = address.strip_prefix("0:").unwrap_or(address);
    number.strip_prefix('0').filter(|rest| rest.len() == 3).unwrap_or(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Makes a device. `class`: its class. `description`: the text of the emulator.
    fn device(class: &str, description: &str) -> Device {
        Device::new(Report {
            device: "0:0480".into(),
            class: class.into(),
            kind: "3420".into(),
            description: description.into(),
            enabled: true,
            console: false,
        })
    }

    #[test]
    fn the_description_gives_the_file_and_the_state() {
        for (class, description, source, status) in [
            ("TAPE", "*", "", DeviceStatus::Empty),
            ("TAPE", "t.het [HET] [file 1, block 0]", "t.het", DeviceStatus::Ready),
            (
                "DASD",
                "my disks/d.cckd [cu 3830] [555 cyls]",
                "my disks/d.cckd",
                DeviceStatus::Ready,
            ),
            ("PRT", "prt/prt00e.txt", "prt/prt00e.txt", DeviceStatus::Ready),
            ("DSP", "", "", DeviceStatus::Free),
            ("DSP", "127.0.0.1", "127.0.0.1", DeviceStatus::Connected),
            ("CON", "*syscons prompt", "", DeviceStatus::Ready),
        ] {
            let device = device(class, description);
            assert_eq!((device.source.as_str(), device.status), (source, status), "{description}");
        }
    }

    #[test]
    fn numbers_are_short() {
        for (address, number) in [("0:0480", "480"), ("0:1480", "1480"), ("1:0480", "1:0480")] {
            assert_eq!(short_number(address), number);
        }
    }
}
