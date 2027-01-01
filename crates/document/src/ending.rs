//! Which line ending new text is written with, so an edit does not mix a file's endings
//! (MDEDIT-248).

use std::borrow::Cow;

use mdedit_offsets::{ByteOffset, ByteSpan};

use crate::Document;

/// `bytes` without the `\r\n`, `\n` or `\r` it ends with, or `None` if it ends with none.
pub(crate) fn strip_ending(bytes: &[u8]) -> Option<&[u8]> {
    bytes
        .strip_suffix(b"\r\n")
        .or_else(|| bytes.strip_suffix(b"\n"))
        .or_else(|| bytes.strip_suffix(b"\r"))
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
    /// `text` as it must be written over `span` for none of its endings to join one already there
    /// into a single `\r\n` (MDEDIT-249): an `\n` behind a `\r` is written `\r`, and a `\r` in
    /// front of an `\n` is written `\n`. Where the text is all endings with both to meet, the last is
    /// written `\r\n`.
    #[must_use]
    pub fn fit_endings<'a>(&self, span: ByteSpan, text: &'a str) -> Cow<'a, str> {
        let after_cr = self.byte_before(span.start()) == Some(b'\r');
        let ahead_of_lf = self.byte_at(span.end()) == Some(b'\n');
        let behind_cr = after_cr && text.starts_with('\n');
        if !(behind_cr || ahead_of_lf && text.ends_with('\r')) {
            return Cow::Borrowed(text);
        }
        let mut text = text.to_owned();
        if behind_cr {
            let run = text.len() - text.trim_start_matches('\n').len();
            text.replace_range(..run, &"\r".repeat(run));
        }
        // Asked of the text as rewritten: the `\n`s just made `\r`s may be its last too.
        if ahead_of_lf && text.ends_with('\r') {
            let run = text.len() - text.trim_end_matches('\r').len();
            if after_cr && run == text.len() {
                // As `\n`s they would join the `\r` behind.
                text.push('\n');
            } else {
                text.replace_range(text.len() - run.., &"\n".repeat(run));
            }
        }
        Cow::Owned(text)
    }

    /// Removes `span`, a whole line or the text of one.
    pub(crate) fn remove_lines(&mut self, span: ByteSpan) -> bool {
        let (span, left) = self.line_removal(span);
        self.replace(span, &left).is_ok()
    }

    /// What removing `span` writes, and over what.
    ///
    /// Where that would leave a `\r` against an `\n`, the two would become one ending and a line
    /// would be lost, so the `\r`s before it are written `\n` (MDEDIT-249).
    pub(crate) fn line_removal(&self, span: ByteSpan) -> (ByteSpan, String) {
        let mut start = span.start();
        if self.byte_at(span.end()) == Some(b'\n') {
            while self.byte_before(start) == Some(b'\r') {
                start = ByteOffset::new(start.get() - 1);
            }
        }
        let kept = "\n".repeat(span.start().get() - start.get());
        (ByteSpan::new(start, span.end()), kept)
    }

    fn byte_at(&self, at: ByteOffset) -> Option<u8> {
        self.rope().bytes_at(at.get()).next()
    }

    fn byte_before(&self, at: ByteOffset) -> Option<u8> {
        let before = at.get().checked_sub(1)?;
        self.byte_at(ByteOffset::new(before))
    }

    /// The `\r\n`, `\n` or `\r` starting at `at`, or nothing.
    pub(crate) fn ending_after(&self, at: ByteOffset) -> &'static str {
        let mut bytes = self.rope().bytes_at(at.get());
        match (bytes.next(), bytes.next()) {
            (Some(b'\n'), _) => "\n",
            (Some(b'\r'), Some(b'\n')) => "\r\n",
            (Some(b'\r'), _) => "\r",
            _ => "",
        }
    }

    /// The ending for new text written at the line holding `at`: that line's own, else that of the
    /// line before, else `\n`.
    ///
    /// The neighbours and not the file's majority, so an edit in a mixed file matches what is
    /// around it. The line after is never asked: only the last line has no ending.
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
            [.., b'\r'] => Some("\r"),
            _ => None,
        }
    }
}
