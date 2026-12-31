//! Which line ending new text is written with, so an edit does not mix a file's endings
//! (MDEDIT-248).

use mdedit_offsets::{ByteOffset, ByteSpan};

use crate::Document;

/// `bytes` without the `\r\n` or `\n` it ends with, or `None` if it ends with neither.
pub(crate) fn strip_ending(bytes: &[u8]) -> Option<&[u8]> {
    bytes
        .strip_suffix(b"\r\n")
        .or_else(|| bytes.strip_suffix(b"\n"))
}

/// The lines of `text`, each with its ending: `\r\n`, `\n` or a lone `\r`, which `str` does not
/// split at (MDEDIT-249).
pub(crate) fn lines_inclusive(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = rest.find(['\r', '\n']).map_or(rest.len(), |at| {
            at + if rest[at..].starts_with("\r\n") { 2 } else { 1 }
        });
        let (line, tail) = rest.split_at(end);
        rest = tail;
        Some(line)
    })
}

/// `line` without its ending.
pub(crate) fn line_body(line: &str) -> &str {
    line.strip_suffix("\r\n")
        .or_else(|| line.strip_suffix(['\n', '\r']))
        .unwrap_or(line)
}

impl Document {
    /// The `\r\n` or `\n` starting at `at`, or nothing.
    pub(crate) fn ending_after(&self, at: ByteOffset) -> &'static str {
        let mut bytes = self.rope().bytes_at(at.get());
        match (bytes.next(), bytes.next()) {
            (Some(b'\n'), _) => "\n",
            (Some(b'\r'), Some(b'\n')) => "\r\n",
            _ => "",
        }
    }

    /// The ending for new text written at the line holding `at`: that line's own, else that of the
    /// line before, else `\n`.
    ///
    /// The neighbours and not the file's majority, so an edit in a mixed file matches what is
    /// around it. The line after is never asked: only the last line has no ending, because the rope
    /// breaks at `\n` alone. A lone `\r` is not counted (MDEDIT-249).
    pub(crate) fn ending_at(&self, at: ByteOffset) -> &'static str {
        let line = self.source_line(at);
        let before = line
            .start()
            .get()
            .checked_sub(1)
            .map(|byte| self.source_line(ByteOffset::new(byte)));
        self.ending_of(line)
            .or_else(|| before.and_then(|line| self.ending_of(line)))
            .unwrap_or("\n")
    }

    /// The ending `line` closes with, read off the rope without copying the line.
    fn ending_of(&self, line: ByteSpan) -> Option<&'static str> {
        let end = line.end().get();
        let tail: Vec<u8> = self
            .rope()
            .bytes_at(end.saturating_sub(2).max(line.start().get()))
            .take(end.saturating_sub(line.start().get()).min(2))
            .collect();
        match tail.as_slice() {
            [.., b'\r', b'\n'] => Some("\r\n"),
            [.., b'\n'] => Some("\n"),
            _ => None,
        }
    }
}
