// SPDX-License-Identifier: AGPL-3.0-only
//! The things that the operating system needs from the operator.

use crate::{Device, DeviceKind};

/// Something that the operating system needs from the operator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Prompt {
    /// A program needs a tape.
    Tape {
        /// The number of the drive as the operating system writes it, such as `480`.
        drive: String,
        /// The name of the tape.
        volume: String,
    },
    /// The operating system starts and asks for its parameters.
    Parameters,
    /// A program waits for the reply with this number.
    Reply {
        /// The number of the reply.
        number: u8,
        /// The question.
        text: String,
    },
}

impl Prompt {
    /// Finds a prompt in a line of MVS.
    ///
    /// - `line`: the line.
    fn find(line: &str) -> Option<Self> {
        let line = line.trim_start();
        if line.trim_start_matches('*').starts_with("IEA101A") {
            return Some(Self::Parameters);
        }
        // For example: `*IEF233A M 480,BACKUP,,JOB,STEP` or `*IEC501A M 480,BACKUP,SL,...`.
        if let Some((_, mount)) =
            ["IEF233A M ", "IEC501A M "].iter().find_map(|id| line.split_once(id))
        {
            let mut parts = mount.split(',');
            let drive = parts.next()?.trim().to_owned();
            return Some(Self::Tape {
                drive,
                volume: parts.next().unwrap_or_default().trim().to_owned(),
            });
        }
        // For example: `*01 $HASP426 SPECIFY OPTIONS`.
        let (number, text) = line.strip_prefix('*')?.split_once(' ')?;
        let number = Some(number).filter(|number| number.len() == 2)?.parse().ok()?;
        Some(Self::Reply { number, text: text.trim().to_owned() })
    }

    /// Returns the start of the reply that the user must complete.
    pub fn answer(&self) -> Option<String> {
        match self {
            Self::Tape { .. } => None,
            Self::Parameters => Some("r 0,".into()),
            Self::Reply { number, .. } => Some(format!("r {number},")),
        }
    }
}

/// The open prompts of a machine, from the oldest to the newest.
#[derive(Debug, Default)]
pub struct Prompts {
    open: Vec<Prompt>,
}

impl Prompts {
    /// Examines a line of the operating system.
    ///
    /// - `line`: the line.
    pub(crate) fn read(&mut self, line: &str) {
        // MVS prints nothing before it has its parameters. Thus a new line tells that somebody
        // answered, such as a script or a different client.
        if !line.trim().is_empty() {
            self.open.retain(|open| *open != Prompt::Parameters);
        }
        if let Some(prompt) = Prompt::find(line) {
            // A second request for the same thing replaces the first one.
            self.open.retain(|open| !open.is_same(&prompt));
            self.open.push(prompt);
        } else if let Some((_, number)) = line.split_once("IEE600I REPLY TO ") {
            self.close(number.split_whitespace().next());
        }
    }

    /// Examines a line that the user typed for the operating system.
    ///
    /// - `line`: the line.
    pub(crate) fn answer(&mut self, line: &str) {
        let line = line.trim().to_lowercase();
        let number = ["reply ", "r "].iter().find_map(|name| line.strip_prefix(name));
        if let Some(number) = number {
            self.close(number.split(',').next());
        }
    }

    /// Removes the question with a number.
    ///
    /// - `number`: the digits of the number.
    fn close(&mut self, number: Option<&str>) {
        let Some(number) = number.and_then(|number| number.trim().parse::<u8>().ok()) else {
            return;
        };
        self.open.retain(|prompt| match prompt {
            Prompt::Tape { .. } => true,
            Prompt::Parameters => number != 0,
            Prompt::Reply { number: open, .. } => *open != number,
        });
    }

    /// Removes the requests for tapes that are in their drives now.
    ///
    /// - `before`: the devices before the change.
    /// - `devices`: the devices now.
    pub(crate) fn examine(&mut self, before: &[Device], devices: &[Device]) {
        let source = |devices: &[Device], drive: &str| {
            let mut drives = devices.iter().filter(|device| device.kind == DeviceKind::Tape);
            drives.find(|device| is_number(device, drive)).map(|device| device.source.clone())
        };
        self.open.retain(|prompt| match prompt {
            Prompt::Tape { drive, .. } => match source(devices, drive) {
                // An old tape in the drive is not the answer. Only a change is.
                Some(file) => file.is_empty() || source(before, drive) == Some(file),
                None => true,
            },
            _ => true,
        });
    }

    /// Removes all prompts.
    pub(crate) fn clear(&mut self) {
        self.open.clear();
    }

    /// Returns the open prompts, from the oldest to the newest.
    pub fn open(&self) -> &[Prompt] {
        &self.open
    }

    /// Returns the name of the tape that a drive needs.
    ///
    /// - `device`: the drive.
    pub fn tape_for(&self, device: &Device) -> Option<&str> {
        self.open.iter().find_map(|prompt| match prompt {
            Prompt::Tape { drive, volume } if is_number(device, drive) => Some(volume.as_str()),
            _ => None,
        })
    }
}

impl Prompt {
    /// Returns true if the two prompts ask for the same thing.
    ///
    /// - `other`: the other prompt.
    fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Tape { drive, .. }, Self::Tape { drive: other, .. }) => drive == other,
            (Self::Reply { number, .. }, Self::Reply { number: other, .. }) => number == other,
            (Self::Parameters, Self::Parameters) => true,
            _ => false,
        }
    }
}

/// Returns true if a device has this number.
///
/// - `device`: the device.
/// - `number`: the number with three or four digits.
fn is_number(device: &Device, number: &str) -> bool {
    crate::short_number(number).eq_ignore_ascii_case(device.number())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_of_mvs_give_prompts() {
        let tape = |volume: &str| Prompt::Tape { drive: "480".into(), volume: volume.into() };
        let reply = Prompt::Reply { number: 1, text: "$HASP426 SPECIFY OPTIONS".into() };
        for (line, prompt) in [
            ("IEA101A SPECIFY SYSTEM PARAMETERS FOR RELEASE 03.8 .VS2", Some(Prompt::Parameters)),
            ("*IEF233A M 480,BACKUP,,BACKUP,DUMP", Some(tape("BACKUP"))),
            ("10.57.02 JOB    3 *IEC501A M 480,WORK01,SL,1600 BPI,JOB,STEP", Some(tape("WORK01"))),
            ("*01 $HASP426 SPECIFY OPTIONS", Some(reply)),
            ("IEF233A is the message for a mount", None),
            ("*", None),
            ("$HASP373 BACKUP   STARTED", None),
        ] {
            assert_eq!(Prompt::find(line), prompt, "{line}");
        }
    }

    #[test]
    fn a_reply_closes_its_question() {
        let mut prompts = Prompts::default();
        prompts.read("IEA101A SPECIFY SYSTEM PARAMETERS");
        prompts.answer("R 0,clpa");
        assert!(prompts.open().is_empty());
        prompts.read("IEA101A SPECIFY SYSTEM PARAMETERS");
        prompts.read(" ");
        assert_eq!(prompts.open(), [Prompt::Parameters]);
        prompts.read("*01 FIRST QUESTION");
        prompts.read("*02 SECOND QUESTION");
        prompts.read("*02 SECOND QUESTION");
        assert_eq!(prompts.open().len(), 2);
        prompts.answer("d t");
        prompts.read("IEE600I REPLY TO 01 IS;'YES'");
        assert_eq!(prompts.open().len(), 1);
        assert_eq!(prompts.open()[0].answer().as_deref(), Some("r 2,"));
    }
}
