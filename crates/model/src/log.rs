// SPDX-License-Identifier: AGPL-3.0-only
//! The lines of the page "Messages".

use gui_protocol::{Event, EventKind};
use std::collections::VecDeque;

/// The number of lines that the log keeps.
const LIMIT: usize = 10_000;

/// The source of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    /// The operating system wrote the line.
    System,
    /// The emulator wrote the line.
    Emulator,
    /// The user typed the line.
    User,
    /// Something was not successful.
    Error,
}

/// A line of the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The time in milliseconds after the start of 1970, UTC.
    pub time: u64,
    /// The source.
    pub kind: LineKind,
    /// The text.
    pub text: String,
}

/// The newest lines.
#[derive(Debug, Default)]
pub struct Log {
    lines: VecDeque<Line>,
}

impl Log {
    /// Adds a line, and removes the oldest one if there are too many.
    ///
    /// - `line`: the line.
    pub(crate) fn add(&mut self, line: Line) {
        if self.lines.len() == LIMIT {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
    }

    /// Adds the line of an event, if it has one.
    ///
    /// - `event`: the event.
    pub(crate) fn add_event(&mut self, event: &Event) {
        let kind = match event.kind {
            EventKind::System | EventKind::Printed => LineKind::System,
            EventKind::Error | EventKind::Halted => LineKind::Error,
            EventKind::Message | EventKind::Ended | EventKind::Other => LineKind::Emulator,
            // The text of these events only tells that a console needs the operator.
            EventKind::Asked | EventKind::Rang => return,
            // The tables of the window show these changes.
            EventKind::Device | EventKind::Cpu => return,
        };
        for text in event.text.lines() {
            self.add(Line { time: event.time, kind, text: text.trim_end().to_owned() });
        }
    }

    /// Returns the lines, from the oldest to the newest.
    pub fn lines(&self) -> &VecDeque<Line> {
        &self.lines
    }

    /// Returns the lines that contain a text. Uppercase and lowercase letters are the same.
    ///
    /// - `text`: the text. All lines contain the empty text.
    pub fn find(&self, text: &str) -> Vec<&Line> {
        let text = text.to_lowercase();
        self.lines.iter().filter(|line| line.text.to_lowercase().contains(&text)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_keeps_the_newest_lines() {
        let mut log = Log::default();
        for number in 0..LIMIT as u64 + 5 {
            log.add(Line { time: number, kind: LineKind::System, text: format!("Line {number}") });
        }
        assert_eq!(log.lines().len(), LIMIT);
        assert_eq!(log.lines()[0].time, 5);
        assert_eq!(log.find("LINE 10004").len(), 1);
    }
}
