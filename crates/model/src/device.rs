// SPDX-License-Identifier: AGPL-3.0-only
//! The devices of a machine.

use gui_protocol::{Device as Report, Tape};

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
    /// The operator stopped the device.
    Stopped,
    /// The computer with the emulator cannot do an operation of the device.
    Failed,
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
    /// The position of the tape in the drive.
    pub tape: Option<Tape>,
    /// The last error of the computer with the emulator.
    pub error: Option<String>,
    /// True if the window can show the text that the device wrote.
    pub has_output: bool,
}

impl Device {
    /// Makes a device from the data of the emulator.
    ///
    /// - `report`: the data.
    pub(crate) fn new(report: Report) -> Self {
        let kind = DeviceKind::of(&report.class);
        let status = match kind {
            _ if report.error.is_some() => DeviceStatus::Failed,
            _ if report.stopped => DeviceStatus::Stopped,
            DeviceKind::Terminal if report.client.is_some() => DeviceStatus::Connected,
            DeviceKind::Terminal => DeviceStatus::Free,
            _ if report.empty => DeviceStatus::Empty,
            _ => DeviceStatus::Ready,
        };
        Self {
            kind,
            status,
            source: report.client.or(report.medium).unwrap_or_default(),
            address: report.device,
            model: report.kind,
            is_window_console: report.console,
            tape: report.tape,
            error: report.error,
            has_output: report.has_output,
        }
    }

    /// Returns the kind and the number, such as `Disk 190`.
    pub fn title(&self) -> String {
        format!("{} {}", self.kind.name(), self.number())
    }

    /// Returns the kind and the number for the middle of a sentence, such as `disk 190`.
    pub fn title_in_text(&self) -> String {
        format!("{} {}", self.kind.name().to_lowercase(), self.number())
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

    #[test]
    fn the_data_give_the_source_and_the_state() {
        for (class, data, source, status) in [
            ("TAPE", r#""empty":true"#, "", DeviceStatus::Empty),
            ("TAPE", r#""medium":"t.het""#, "t.het", DeviceStatus::Ready),
            ("RDR", r#""medium":"3505","empty":true"#, "3505", DeviceStatus::Empty),
            ("PRT", r#""medium":"a.txt","stopped":true"#, "a.txt", DeviceStatus::Stopped),
            ("PRT", r#""medium":"a.txt","error":"disk full""#, "a.txt", DeviceStatus::Failed),
            ("DSP", r#""has_output":false"#, "", DeviceStatus::Free),
            ("DSP", r#""client":"10.0.0.1""#, "10.0.0.1", DeviceStatus::Connected),
        ] {
            let text = format!(
                r#"{{"device":"0:0480","class":"{class}","type":"x","console":false,{data}}}"#
            );
            let device = Device::new(serde_json::from_str(&text).unwrap());
            assert_eq!((device.source.as_str(), device.status), (source, status), "{data}");
        }
    }

    #[test]
    fn numbers_are_short() {
        for (address, number) in [("0:0480", "480"), ("0:1480", "1480"), ("1:0480", "1:0480")] {
            assert_eq!(short_number(address), number);
        }
    }
}
