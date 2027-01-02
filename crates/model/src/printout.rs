// SPDX-License-Identifier: AGPL-3.0-only
//! The text that a printer wrote.

use gui_protocol::Output;

/// The window shows only this number of bytes from the end of a file that is there already.
const LIMIT: u64 = 4 * 1024 * 1024;

/// A line of a printer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PrintLine {
    /// The text.
    pub text: String,
    /// True if the line is the first one of a page.
    pub starts_page: bool,
}

/// The text that a printer wrote.
#[derive(Clone, Debug, Default)]
pub struct Printout {
    /// The complete lines.
    pub lines: Vec<PrintLine>,
    /// The start of the next line, without its line end.
    rest: String,
    /// The number of bytes that this object has.
    offset: u64,
    /// True if the window does not show the start of the file.
    pub is_cut: bool,
}

impl Printout {
    /// Returns the lines that contain a text. Uppercase and lowercase letters are the same.
    ///
    /// - `text`: the text. All lines contain the empty text.
    pub fn find(&self, text: &str) -> Vec<&PrintLine> {
        let text = text.to_lowercase();
        let is_found =
            |line: &&PrintLine| text.is_empty() || line.text.to_lowercase().contains(&text);
        self.lines.iter().filter(is_found).collect()
    }

    /// Returns the number of bytes before the next part.
    pub(crate) fn offset(&self) -> u64 {
        self.offset
    }

    /// Adds a part. The result is true if the emulator has more text.
    ///
    /// - `part`: the part that starts at the offset.
    pub(crate) fn add(&mut self, part: &Output) -> bool {
        if part.size < self.offset {
            // The printer has a new file.
            *self = Self::default();
            return true;
        }
        if self.offset == 0 && part.size > LIMIT {
            (self.offset, self.is_cut) = (part.size - LIMIT, true);
            return true;
        }
        self.offset = part.next;
        self.rest.push_str(&part.text);
        // The last piece has no line end yet.
        let end = self.rest.rfind('\n').map_or(0, |end| end + 1);
        let complete: String = self.rest.drain(..end).collect();
        self.lines.extend(complete.lines().map(read_line));
        part.next < part.size && !part.text.is_empty()
    }
}

/// Reads a line. A carriage return in a line prints more characters on the same line.
///
/// - `line`: the line, without its line end.
fn read_line(line: &str) -> PrintLine {
    let starts_page = line.contains('\u{c}');
    let mut characters: Vec<char> = Vec::new();
    for layer in line.split('\r') {
        for (column, character) in layer.chars().filter(|one| *one != '\u{c}').enumerate() {
            match characters.get_mut(column) {
                Some(_) if character == ' ' => {}
                Some(old) => *old = character,
                None => characters.push(character),
            }
        }
    }
    let text: String = characters.into_iter().collect();
    PrintLine { text: text.trim_end().to_owned(), starts_page }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Makes a part at the end of a file.
    fn part(text: &str, next: u64) -> Output {
        Output { text: text.into(), next, size: next }
    }

    #[test]
    fn parts_become_lines() {
        let mut printout = Printout::default();
        assert!(!printout.add(&part("FIRST\r\nSEC", 10)));
        assert!(!printout.add(&part("OND\n\u{c}PAGE 2\n", 22)));
        let lines: Vec<_> =
            printout.lines.iter().map(|line| (line.text.as_str(), line.starts_page)).collect();
        assert_eq!(lines, [("FIRST", false), ("SECOND", false), ("PAGE 2", true)]);
        assert_eq!(printout.offset(), 22);

        assert!(printout.add(&part("", 3)));
        assert!(printout.lines.is_empty() && printout.offset() == 0);
    }

    #[test]
    fn a_large_file_shows_its_end() {
        let mut printout = Printout::default();
        assert!(printout.add(&Output { text: "A\n".into(), next: 2, size: LIMIT + 5 }));
        assert_eq!((printout.offset(), printout.is_cut, printout.lines.len()), (5, true, 0));
    }

    #[test]
    fn a_line_can_have_two_layers() {
        assert_eq!(read_line("TOTAL    5\r_____").text, "_____    5");
        assert_eq!(read_line("AB\r  C D").text, "ABC D");
    }
}
