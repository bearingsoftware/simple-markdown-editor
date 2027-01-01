//! Open tabs as lightweight handles, and the session file that restores them.
//!
//! # A tab is a handle until it becomes visible
//!
//! `AGENTS.md` states the rule and names the reason: every large-session failure in the competition
//! comes from materialising every open document at once, and the ≤50 MB baseline does not survive
//! it. Obsidian's `DeferredView` is identified in `docs/research/01-editor-landscape.md` as the only
//! implementation in this category that gets it right.
//!
//! So a [`Tab`] is a path, a name and a remembered caret. The [`Document`] behind it does not exist
//! until something displays it, and restoring a session of two hundred tabs reads one file — the one
//! that was active.
//!
//! # The session file is untrusted input
//!
//! Every path out of it goes through [`path::validate`] before anything opens it, and an entry that
//! fails is skipped rather than taking the whole session down with it. See that module for the
//! threat model, which on Windows is mostly about UNC paths rather than traversal.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use mdedit_document::{Document, Selection};
use mdedit_file::LoadedFile;
use mdedit_language::Language;
use mdedit_offsets::{ByteOffset, ByteSpan};
use serde::{Deserialize, Serialize};

mod atomic;
pub mod path;
pub mod recent;
pub mod snapshot;

pub use path::PathRejected;

/// The session format this build writes.
const FORMAT_VERSION: u32 = 1;

/// Most tabs a session file may restore.
///
/// A bound on attacker-controlled input, not a judgement about how many tabs anyone needs. Without
/// it a crafted file could ask for millions of handles before a single path is checked.
const MAX_TABS: usize = 1_000;

/// Largest session file that will be read, in bytes.
const MAX_SESSION_BYTES: u64 = 4 * 1024 * 1024;

/// Why a session could not be read or written.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SessionError {
    /// The session file could not be read or written.
    #[error("{action} session at {path}: {source}")]
    Io {
        /// What was being attempted.
        action: &'static str,
        /// The session file.
        path: PathBuf,
        /// The underlying failure.
        source: std::io::Error,
    },

    /// The session file is not valid JSON, or not the shape this build understands.
    #[error("session at {path} is malformed: {detail}")]
    Malformed {
        /// The session file.
        path: PathBuf,
        /// What was wrong.
        detail: String,
    },

    /// The session file is larger than [`MAX_SESSION_BYTES`].
    #[error("session at {path} is {size} bytes, larger than the {MAX_SESSION_BYTES} byte limit")]
    TooLarge {
        /// The session file.
        path: PathBuf,
        /// Its size.
        size: u64,
    },

    /// A tab could not be opened.
    #[error("{0}")]
    File(#[from] mdedit_file::FileError),

    /// A tab index that does not exist.
    #[error("no tab at index {0}")]
    NoSuchTab(usize),
}

/// Where a tab's contents came from.
///
/// An enum rather than an `Option<PathBuf>` because the two cases behave differently everywhere that
/// matters — what the tab is called, whether it counts as modified, whether it can be saved without
/// asking, and whether the session file mentions it at all. Making that a nullable path would leave
/// each of those decisions to be remembered at the call site.
#[derive(Debug)]
enum Origin {
    /// Backed by a file, which may not have been read yet.
    File(PathBuf),
    /// Never saved anywhere. Carries the number that names it, so "Untitled 2" stays "Untitled 2"
    /// when "Untitled 1" is closed.
    Untitled(u32),
    /// Written by the editor rather than by a person — the keyboard-shortcuts reference. Carries its
    /// own name, and is never written to the session file: it can be regenerated, and restoring a
    /// stale copy of a reference document is worse than not restoring it.
    Generated(String),
    /// Restored from a stored copy without its file, which has gone or is on a network. Carries
    /// that file's plain name, never a path. Never saved anywhere, as `Untitled` is.
    Recovered(String),
}

/// A file that is open in the editor.
///
/// Holds no [`Document`] until [`Workspace::activate`] materialises one — except for an untitled
/// tab, which has nothing to defer and is open from the moment it exists.
#[derive(Debug)]
pub struct Tab {
    origin: Origin,
    /// Identifies this tab's recovery snapshot. See [`Workspace::next_snapshot_id`].
    snapshot_id: u64,
    /// Where the caret was when the session was saved, restored on materialisation.
    caret: ByteOffset,
    /// `None` while this tab is deferred. The whole point of the type.
    open: Option<OpenTab>,
}

/// A tab that has been displayed, and therefore read.
#[derive(Debug)]
pub struct OpenTab {
    /// The buffer, with its own undo history and caret.
    pub document: Document,
    /// The bytes as they were on disk, for the byte-identical save path. `None` for a buffer that
    /// has never been on disk — there is nothing to be identical to.
    pub file: Option<LoadedFile>,
}

impl Tab {
    /// The file this tab shows, or `None` for a buffer that has never been saved.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        match &self.origin {
            Origin::File(path) => Some(path),
            Origin::Untitled(_) | Origin::Generated(_) | Origin::Recovered(_) => None,
        }
    }

    /// Identifies this tab's crash-recovery snapshot, stably across other tabs closing.
    #[must_use]
    pub fn snapshot_id(&self) -> u64 {
        self.snapshot_id
    }

    /// Whether this tab has never been saved anywhere.
    #[must_use]
    pub fn is_untitled(&self) -> bool {
        matches!(self.origin, Origin::Untitled(_) | Origin::Recovered(_))
    }

    /// The name of the file this buffer was restored from, if it came back without it.
    #[must_use]
    pub fn recovered_name(&self) -> Option<&str> {
        match &self.origin {
            Origin::Recovered(name) => Some(name),
            Origin::File(_) | Origin::Untitled(_) | Origin::Generated(_) => None,
        }
    }

    /// The file name Save As offers.
    #[must_use]
    pub fn suggested_name(&self) -> String {
        self.recovered_name()
            .map_or_else(|| self.display_name(), str::to_owned)
    }

    /// The name to put on the tab strip.
    #[must_use]
    pub fn display_name(&self) -> String {
        match &self.origin {
            Origin::File(path) => path.file_name().map_or_else(
                || path.display().to_string(),
                |name| name.to_string_lossy().into_owned(),
            ),
            Origin::Untitled(number) => format!("Untitled {number}"),
            Origin::Generated(name) => name.clone(),
            Origin::Recovered(name) => format!("{name} (recovered)"),
        }
    }

    /// Whether this tab has been read from disk yet.
    #[must_use]
    pub fn is_materialised(&self) -> bool {
        self.open.is_some()
    }

    /// The open document, if this tab has been displayed.
    #[must_use]
    pub fn open(&self) -> Option<&OpenTab> {
        self.open.as_ref()
    }

    /// Whether the buffer differs from the file on disk.
    ///
    /// A deferred tab is never modified: nothing has been able to edit it. An untitled one is
    /// modified as soon as it has anything in it, because there is nothing on disk to compare
    /// against and closing it would lose whatever is there.
    #[must_use]
    pub fn is_modified(&self) -> bool {
        self.open.as_ref().is_some_and(|open| match &open.file {
            Some(file) => open.document.to_string() != file.text(),
            None => !open.document.is_empty(),
        })
    }
}

/// Every open tab, and which one is showing.
#[derive(Debug, Default)]
pub struct Workspace {
    tabs: Vec<Tab>,
    active: Option<usize>,
    /// How many untitled buffers have been made this run, so the next one gets a fresh number.
    next_untitled: u32,
    /// The next snapshot id. Counts up and is never reused, so a tab keeps its recovery file
    /// across a close-and-reopen of its neighbours — an index would not, because closing tab 0
    /// renumbers every tab after it.
    next_snapshot_id: u64,
    /// Numbers an earlier run stored something under. Never handed out as fresh.
    reserved_snapshot_ids: BTreeSet<u64>,
    /// How a path becomes a language, or `None` to read everything as the document's default.
    ///
    /// Injected rather than decided here. Choosing a language means knowing which languages exist,
    /// and this crate is about tabs and files — a dependency on every parser the editor will ever
    /// support does not belong in it. The app knows; see `mdedit_app::detect`.
    language_for: Option<LanguageFor>,
    /// Where the window was last left. Plain data: it is untrusted until the app validates it.
    window: Option<WindowPlacement>,
}

/// Where the window sits, as the session file records it.
///
/// The position is the **physical** outer position, because monitor rectangles are physical on
/// Windows. The size is the **logical** inner size, so a window moved to a monitor with a different
/// scale keeps a sensible size. Nothing here is trusted: it comes from a file.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowPlacement {
    /// Physical outer x.
    pub x: i32,
    /// Physical outer y.
    pub y: i32,
    /// Logical inner width.
    pub width: f64,
    /// Logical inner height.
    pub height: f64,
    /// Whether the window was maximised. `x`..`height` are then the rectangle it restores to.
    pub maximized: bool,
}

/// A placement that does not parse is dropped rather than failing the file, so a bad one costs the
/// window position and not the tab list.
fn lenient_placement<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<WindowPlacement>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

/// How a path becomes a language. See [`Workspace::with_language_resolver`].
pub type LanguageFor = fn(&Path) -> &'static dyn Language;

/// A session entry that was refused, so the caller can say so rather than silently losing a tab.
#[derive(Debug)]
pub struct SkippedTab {
    /// Why it was refused.
    pub reason: PathRejected,
}

impl Workspace {
    /// An empty workspace.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records where the window is, for the next session write.
    pub fn set_window_placement(&mut self, placement: Option<WindowPlacement>) {
        self.window = placement;
    }

    /// Where the window was left. Unvalidated: see `mdedit_app::placement::restorable`.
    #[must_use]
    pub fn window_placement(&self) -> Option<WindowPlacement> {
        self.window
    }

    /// The next unused snapshot id.
    fn take_snapshot_id(&mut self) -> u64 {
        loop {
            self.next_snapshot_id += 1;
            if !self.reserved_snapshot_ids.contains(&self.next_snapshot_id) {
                return self.next_snapshot_id;
            }
        }
    }

    /// Keeps `stored` out of the fresh numbers, and renumbers any tab already holding one of them.
    /// Call before anything is stored under a tab's number.
    pub fn reserve_snapshot_ids(&mut self, stored: impl IntoIterator<Item = u64>) {
        self.reserved_snapshot_ids.extend(stored);
        for index in 0..self.tabs.len() {
            if self
                .reserved_snapshot_ids
                .contains(&self.tabs[index].snapshot_id)
            {
                self.tabs[index].snapshot_id = self.take_snapshot_id();
            }
        }
    }

    /// Gives tab `index` the number its recovery copy is already stored under. `id` must have been
    /// reserved, and be adopted by one tab only.
    pub fn adopt_snapshot_id(&mut self, index: usize, id: u64) {
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.snapshot_id = id;
        }
    }

    /// Sets how a path chooses a language. Without one, every file is read as Markdown.
    pub fn with_language_resolver(&mut self, resolver: LanguageFor) {
        self.language_for = resolver.into();
    }

    /// The open tabs, in strip order.
    #[must_use]
    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    /// Which tab is showing.
    #[must_use]
    pub fn active(&self) -> Option<usize> {
        self.active
    }

    /// The open document of the visible tab, if there is one and it has been displayed.
    #[must_use]
    pub fn active_open(&self) -> Option<&OpenTab> {
        self.active
            .and_then(|index| self.tabs.get(index))
            .and_then(Tab::open)
    }

    /// As [`active_open`](Self::active_open), mutably.
    pub fn active_open_mut(&mut self) -> Option<&mut OpenTab> {
        let index = self.active?;
        self.tabs.get_mut(index)?.open.as_mut()
    }

    /// The path of the visible tab.
    #[must_use]
    pub fn active_path(&self) -> Option<&Path> {
        self.active
            .and_then(|index| self.tabs.get(index))
            .and_then(Tab::path)
    }

    /// Replaces the visible tab's record of what is on disk, after a save.
    pub fn set_active_file(&mut self, file: LoadedFile) {
        if let Some(open) = self.active_open_mut() {
            open.file = Some(file);
        }
    }

    /// Forgets what tab `index` believed was on disk, because it is not there any more.
    ///
    /// Not the same as closing it: the buffer stays, and [`Tab::is_modified`] falls through to the
    /// rule for a buffer that has never been on disk, so anything in it counts as unsaved work.
    pub fn forget_file(&mut self, index: usize) {
        if let Some(open) = self.tabs.get_mut(index).and_then(|tab| tab.open.as_mut()) {
            open.file = None;
        }
    }

    /// Re-reads tab `index` from disk, replacing whatever is in its buffer.
    ///
    /// The buffer becomes unmodified by construction: both halves of what
    /// [`Tab::is_modified`] compares are replaced together, so they cannot disagree. Re-read with
    /// [`mdedit_file::reload`] rather than `load`, so a file opened as windows-1252 does not come
    /// back as UTF-8 because the caller happened to reload it.
    ///
    /// The edit goes through [`Document::replace`] and so lands in the undo history. Deliberate: a
    /// reload that discarded local edits is the one operation in this editor a user is most likely
    /// to want back, and Ctrl+Z gives it to them.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoSuchTab`] if there is no such tab, or if it is untitled or has never been
    /// displayed — in either case there is nothing on disk to re-read. Reading failures propagate as
    /// [`SessionError::File`].
    pub fn reload_tab(&mut self, index: usize) -> Result<(), SessionError> {
        let tab = self
            .tabs
            .get_mut(index)
            .ok_or(SessionError::NoSuchTab(index))?;
        let Origin::File(path) = &tab.origin else {
            return Err(SessionError::NoSuchTab(index));
        };
        let path = path.clone();
        let open = tab.open.as_mut().ok_or(SessionError::NoSuchTab(index))?;
        let previous = open.file.as_ref().ok_or(SessionError::NoSuchTab(index))?;

        let file = mdedit_file::reload(&path, previous)?;
        let whole = ByteSpan::new(ByteOffset::ZERO, ByteOffset::new(open.document.len_bytes()));
        // The only way this fails is a span outside the document, and the span is the document.
        if open.document.replace(whole, file.text()).is_ok() {
            open.file = Some(file);
        }
        Ok(())
    }

    /// Re-reads a tab as `encoding`, whatever it was read as before (MDEDIT-42).
    ///
    /// [`reload_tab`](Self::reload_tab) deliberately re-reads with the encoding a file already had,
    /// which is what a caller wants after saving. This is the other case: the user has looked at
    /// mojibake and said what the file actually is.
    ///
    /// The edit goes through [`Document::replace`] for the same reason a reload does, so Ctrl+Z
    /// gives back whatever it displaced.
    ///
    /// # Errors
    ///
    /// As [`reload_tab`](Self::reload_tab). A file that is not valid in `encoding` fails as
    /// [`SessionError::File`] and **the buffer is left exactly as it was** — reading happens before
    /// anything is replaced, so a wrong guess costs nothing.
    pub fn reopen_tab_as(
        &mut self,
        index: usize,
        choice: mdedit_file::Choice,
    ) -> Result<(), SessionError> {
        let tab = self
            .tabs
            .get_mut(index)
            .ok_or(SessionError::NoSuchTab(index))?;
        let Origin::File(path) = &tab.origin else {
            return Err(SessionError::NoSuchTab(index));
        };
        let path = path.clone();
        // Read first, so a wrong guess costs nothing: the buffer is only touched once there is
        // something to put in it.
        let file = mdedit_file::load_with(&path, choice)?;

        if let Some(open) = tab.open.as_mut() {
            let whole = ByteSpan::new(ByteOffset::ZERO, ByteOffset::new(open.document.len_bytes()));
            // The only way this fails is a span outside the document, and the span is the document.
            if open.document.replace(whole, file.text()).is_ok() {
                open.file = Some(file);
            }
            return Ok(());
        }

        // **The tab never opened**, which is the case this whole feature exists for: a windows-1252
        // file is not valid UTF-8, so `activate` failed and left a handle with nothing behind it.
        // Reopening it as what it actually is has to *materialise* it rather than replace text that
        // was never read — and if it did not, the one file a user most needs this for would be the
        // one it could not help with.
        let document = match self.language_for {
            Some(resolve) => Document::with_text(file.text(), resolve(&path)),
            None => Document::from(file.text()),
        };
        self.tabs[index].open = Some(OpenTab {
            document,
            file: Some(file),
        });
        Ok(())
    }

    /// How many tabs have actually been read from disk.
    ///
    /// Exists to be asserted on. "Restoring two hundred tabs opens at most the visible one" is only
    /// a real guarantee if a test can check it, rather than someone watching a memory graph.
    #[must_use]
    pub fn materialised_count(&self) -> usize {
        self.tabs.iter().filter(|tab| tab.is_materialised()).count()
    }

    /// Adds a tab for `path` without reading it.
    ///
    /// Returns the index of the new tab, or of the existing one if the file is already open.
    pub fn add(&mut self, path: PathBuf) -> usize {
        if let Some(existing) = self
            .tabs
            .iter()
            .position(|tab| tab.path() == Some(path.as_path()))
        {
            return existing;
        }
        let snapshot_id = self.take_snapshot_id();
        self.tabs.push(Tab {
            origin: Origin::File(path),
            snapshot_id,
            caret: ByteOffset::ZERO,
            open: None,
        });
        self.tabs.len() - 1
    }

    /// Adds an empty buffer that has never been saved, and returns its index.
    ///
    /// Open from the moment it exists: there is nothing to defer, since there is no file to read.
    /// The number counts up and is never reused while the editor runs, so closing "Untitled 1" does
    /// not make the next one "Untitled 1" again while it is still on screen.
    pub fn add_untitled(&mut self) -> usize {
        // **Plain, not Markdown** (MDEDIT-93). A new buffer has no name, and the name is the only
        // thing this editor will read to decide what a file is. It becomes Markdown at the moment it
        // is saved as `.md`, through `bind_to_path`.
        self.add_untitled_holding(Document::in_language(&mdedit_language::PLAIN))
    }

    /// As [`add_untitled`](Self::add_untitled), for a buffer that already exists: its text, history,
    /// selection and language come with it.
    pub fn add_untitled_holding(&mut self, document: Document) -> usize {
        self.next_untitled = self.next_untitled.saturating_add(1);
        let snapshot_id = self.take_snapshot_id();
        self.tabs.push(Tab {
            origin: Origin::Untitled(self.next_untitled),
            snapshot_id,
            caret: ByteOffset::ZERO,
            open: Some(OpenTab {
                document,
                file: None,
            }),
        });
        self.tabs.len() - 1
    }

    /// Adds an empty buffer named after a file it is not bound to, and returns its index. A `name`
    /// with nothing usable in it gives an ordinary untitled tab.
    pub fn add_recovered(&mut self, name: &str) -> usize {
        let Some(name) = path::plain_name(name) else {
            return self.add_untitled();
        };
        let document = match self.language_for {
            Some(resolve) => Document::in_language(resolve(Path::new(&name))),
            None => Document::from(""),
        };
        let snapshot_id = self.take_snapshot_id();
        self.tabs.push(Tab {
            origin: Origin::Recovered(name),
            snapshot_id,
            caret: ByteOffset::ZERO,
            open: Some(OpenTab {
                document,
                file: None,
            }),
        });
        self.tabs.len() - 1
    }

    /// Adds a tab holding text the editor generated, named `name`, and returns its index.
    ///
    /// Untitled, because it has never been on disk — but *not modified*, because it carries its own
    /// text as its record of what it would be on disk. A generated reference that asked to be saved
    /// on the way out would be a nuisance rather than a safeguard.
    ///
    /// Save As still works on it and writes exactly what is shown, which is the one thing anybody
    /// would want to do with such a buffer.
    pub fn add_generated(&mut self, name: &str, text: &str) -> usize {
        let snapshot_id = self.take_snapshot_id();
        // Markdown, whatever the resolver would say: there is no path to resolve from, and what
        // this is for is a Markdown document the editor wrote.
        let document = Document::from(text);
        self.tabs.push(Tab {
            origin: Origin::Generated(name.to_owned()),
            snapshot_id,
            caret: ByteOffset::ZERO,
            open: Some(OpenTab {
                document,
                file: Some(mdedit_file::in_memory(text)),
            }),
        });
        self.tabs.len() - 1
    }

    /// Points a tab at a file, after its contents have been written there.
    ///
    /// What makes Save As different from Save: the tab stops being untitled, or stops being the file
    /// it was, and everything downstream — its name, whether it is modified, whether the session
    /// records it — follows from that.
    ///
    /// `file` is what is now on disk, so the modified comparison is against the new bytes rather
    /// than the old ones.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoSuchTab`] for an index that does not exist.
    pub fn bind_to_path(
        &mut self,
        index: usize,
        path: PathBuf,
        file: LoadedFile,
    ) -> Result<(), SessionError> {
        // Read before the tab is borrowed, as `activate` does and for the same reason.
        let resolver = self.language_for;
        let tab = self
            .tabs
            .get_mut(index)
            .ok_or(SessionError::NoSuchTab(index))?;
        let language = resolver.map(|resolve| resolve(&path));
        tab.origin = Origin::File(path);
        if let Some(open) = tab.open.as_mut() {
            open.file = Some(file);
            // **The language comes from the new name** (MDEDIT-93). This used to set the origin and
            // the file and leave the document alone, so an untitled buffer saved as `data.json`
            // stayed Markdown until the tab was closed and reopened. That was a defect on its own;
            // it is also the thing that makes "plain until you save it as something" work at all,
            // because otherwise the answer would only arrive on the next session.
            if let Some(language) = language {
                open.document.set_language(language);
            }
        }
        Ok(())
    }

    /// Makes `index` the visible tab, reading it from disk if this is the first time.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoSuchTab`] for an index that does not exist, or [`SessionError::File`] if
    /// the file cannot be read — it may have been deleted since the session was written.
    pub fn activate(&mut self, index: usize) -> Result<&mut OpenTab, SessionError> {
        // Read before the tab is borrowed, because it is borrowed from the same `self`.
        let resolver = self.language_for;
        let tab = self
            .tabs
            .get_mut(index)
            .ok_or(SessionError::NoSuchTab(index))?;

        if tab.open.is_none() {
            let Some(path) = tab.path() else {
                // An untitled tab has no file to read; it was open from the moment it existed.
                self.active = Some(index);
                return tab.open.as_mut().ok_or(SessionError::NoSuchTab(index));
            };
            // Marked active *before* the read, not after. A file that cannot be decoded — a
            // windows-1252 one, say — leaves a tab with nothing behind it, and that tab is still
            // the one the user is looking at. Setting this only on success meant there was no
            // active tab at all, so MDEDIT-42's Reopen with Encoding had nothing to reopen: the
            // menu was inert on exactly the file it exists to rescue.
            self.active = Some(index);
            let file = mdedit_file::load(path)?;
            let mut document = match resolver {
                Some(resolve) => Document::with_text(file.text(), resolve(path)),
                None => Document::from(file.text()),
            };
            // Put the caret back where the session left it, clamped: the file may have changed on
            // disk since, and a stale offset must not be able to panic a restore.
            let caret = ByteOffset::new(tab.caret.get().min(document.len_bytes()));
            document.set_selection(Selection::caret(caret));
            tab.open = Some(OpenTab {
                document,
                file: Some(file),
            });
        }

        self.active = Some(index);
        // Checked immediately above.
        tab.open.as_mut().ok_or(SessionError::NoSuchTab(index))
    }

    /// Closes a tab, returning whether it had unsaved changes.
    ///
    /// Reports rather than prompts: what to do about unsaved work is a decision for whatever has a
    /// user in front of it, not for the model.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoSuchTab`] for an index that does not exist.
    pub fn close(&mut self, index: usize) -> Result<bool, SessionError> {
        if index >= self.tabs.len() {
            return Err(SessionError::NoSuchTab(index));
        }
        let was_modified = self.tabs[index].is_modified();
        self.tabs.remove(index);

        self.active = match self.active {
            _ if self.tabs.is_empty() => None,
            Some(active) if active > index => Some(active - 1),
            // Closing the active tab shows its neighbour rather than nothing.
            Some(active) if active == index => Some(active.min(self.tabs.len() - 1)),
            other => other,
        };
        Ok(was_modified)
    }

    /// Whether any open tab has unsaved changes.
    #[must_use]
    pub fn has_unsaved_changes(&self) -> bool {
        self.tabs.iter().any(Tab::is_modified)
    }
}

/// The on-disk shape. Deliberately small and boring.
#[derive(Debug, Serialize, Deserialize)]
struct SessionFile {
    version: u32,
    active: Option<usize>,
    tabs: Vec<SessionTab>,
    /// Whether the run that wrote this ended on purpose.
    ///
    /// The snapshots used to carry this signal by existing at all — they were cleared on a clean
    /// exit, so finding one meant the last run had died. MDEDIT-66 made them the store for unsaved
    /// work generally, so they survive an ordinary quit and can no longer say it.
    ///
    /// Moved here because this file is already written at exactly that moment, and because the
    /// absence of the whole file — a run that died before reaching the exit path — reads as `false`
    /// through [`Default`], which is the right answer.
    #[serde(default)]
    clean_exit: bool,
    #[serde(default, deserialize_with = "lenient_placement")]
    window: Option<WindowPlacement>,
}

#[derive(Debug, Serialize, Deserialize)]
struct SessionTab {
    path: PathBuf,
    #[serde(default)]
    caret: usize,
}

impl Workspace {
    /// Writes the tab list and the active tab.
    ///
    /// Only handles are written — never content. A session file is a list of places to look, which
    /// is what makes restoring one cheap.
    ///
    /// # Errors
    ///
    /// [`SessionError::Io`] if the file cannot be written.
    pub fn save_session(&self, path: &Path) -> Result<(), SessionError> {
        self.write_session(path, false)
    }

    /// Writes the session and records that this run ended on purpose.
    ///
    /// Only the exit path calls this. Everything else uses [`save_session`](Self::save_session),
    /// which leaves the marker false — so a session written mid-run and then lost to a crash still
    /// reads as an unclean end, which it was.
    ///
    /// # Errors
    ///
    /// As [`save_session`](Self::save_session).
    pub fn save_session_on_exit(&self, path: &Path) -> Result<(), SessionError> {
        self.write_session(path, true)
    }

    fn write_session(&self, path: &Path, clean_exit: bool) -> Result<(), SessionError> {
        let session = SessionFile {
            version: FORMAT_VERSION,
            clean_exit,
            window: self.window,
            active: self.active,
            // Untitled tabs are left out. The session persists handles, not content — that is what
            // makes restoring one cheap — and an untitled buffer is nothing but content. Writing it
            // here would turn the session file into a place documents live, with its own data-loss
            // questions to answer.
            tabs: self
                .tabs
                .iter()
                .filter_map(|tab| {
                    Some(SessionTab {
                        path: tab.path()?.to_path_buf(),
                        // The live caret if the tab is open, otherwise the one it was restored with.
                        caret: tab
                            .open
                            .as_ref()
                            .map_or(tab.caret, |open| open.document.selection().head())
                            .get(),
                    })
                })
                .collect(),
        };

        let json = serde_json::to_vec_pretty(&session).map_err(|e| SessionError::Malformed {
            path: path.to_path_buf(),
            detail: e.to_string(),
        })?;

        // **Atomic**, like every other state file this crate writes — which this one was not, while
        // `recent.rs` said in a comment that it was. A crash or a full disk part way through
        // truncated `session.json`, and `restore_session` reads a truncated one as `Malformed`: the
        // tab list is gone, and the `clean_exit` marker goes with it, so the *next* launch reports
        // the previous quit as a crash too. MDEDIT-106.
        crate::atomic::write(path, &json).map_err(|e| SessionError::Io {
            action: "writing",
            path: path.to_path_buf(),
            source: e,
        })
    }

    /// Reads a session, skipping any entry whose path is refused.
    ///
    /// **No tab is materialised.** The returned workspace has read the session file and nothing
    /// else; the first document is read when something activates it.
    ///
    /// Entries are skipped rather than fatal, and reported rather than dropped silently: a file
    /// that has since been deleted should cost one tab, not the whole session.
    ///
    /// # Errors
    ///
    /// [`SessionError::Io`] if the file cannot be read, [`SessionError::TooLarge`] if it exceeds
    /// the size limit, or [`SessionError::Malformed`] if it is not the expected shape.
    pub fn restore_session(path: &Path) -> Result<(Self, Vec<SkippedTab>), SessionError> {
        let size = std::fs::metadata(path)
            .map_err(|e| SessionError::Io {
                action: "reading",
                path: path.to_path_buf(),
                source: e,
            })?
            .len();
        if size > MAX_SESSION_BYTES {
            return Err(SessionError::TooLarge {
                path: path.to_path_buf(),
                size,
            });
        }

        let bytes = std::fs::read(path).map_err(|e| SessionError::Io {
            action: "reading",
            path: path.to_path_buf(),
            source: e,
        })?;
        let session: SessionFile =
            serde_json::from_slice(&bytes).map_err(|e| SessionError::Malformed {
                path: path.to_path_buf(),
                detail: e.to_string(),
            })?;

        if session.version != FORMAT_VERSION {
            return Err(SessionError::Malformed {
                path: path.to_path_buf(),
                detail: format!(
                    "version {} is not the {FORMAT_VERSION} this build writes",
                    session.version
                ),
            });
        }

        let mut workspace = Self::new();
        workspace.window = session.window;
        let mut skipped = Vec::new();

        for entry in session.tabs.into_iter().take(MAX_TABS) {
            if let Err(reason) = path::validate(&entry.path) {
                skipped.push(SkippedTab { reason });
                continue;
            }
            let index = workspace.add(entry.path);
            workspace.tabs[index].caret = ByteOffset::new(entry.caret);
        }

        // Clamped rather than trusted: a crafted index must not be able to address past the end,
        // and skipped entries shift everything after them anyway.
        workspace.active = session
            .active
            .filter(|_| !workspace.tabs.is_empty())
            .map(|active| active.min(workspace.tabs.len() - 1));

        Ok((workspace, skipped))
    }
}

/// Whether the run that last wrote the session at `path` ended on purpose.
///
/// Read on its own rather than returned from [`Workspace::restore_session`], because it is wanted in
/// cases where there is no session to restore: a first run, an unreadable file, a run launched with
/// files named on the command line. All of those answer `false`, which is right — none of them is
/// evidence that the last run reached its exit path.
///
/// What it is *for* is the wording. Since MDEDIT-66 the snapshots survive an ordinary quit, so their
/// presence no longer means the last run died, and restoring work after a clean exit should say
/// nothing while restoring it after a crash should say so.
#[must_use]
pub fn last_run_ended_cleanly(path: &Path) -> bool {
    // Any failure is "not cleanly". A file that cannot be read cannot vouch for anything, and the
    // cost of being wrong in this direction is one sentence in a log rather than lost work.
    std::fs::metadata(path).is_ok_and(|data| data.len() <= MAX_SESSION_BYTES)
        && std::fs::read(path).ok().and_then(|bytes| {
            serde_json::from_slice::<SessionFile>(&bytes)
                .ok()
                .map(|session| session.clean_exit)
        }) == Some(true)
}

/// Where the session file lives for this user.
///
/// Per-user, never machine-wide: `AGENTS.md` requires a per-user install that never elevates, and a
/// session file somewhere writable by other accounts would be an obvious way to hand this process a
/// path it should not open.
#[must_use]
pub fn default_session_path() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);

    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")));

    base.map(|base| base.join("SimpleMarkdownEditor").join("session.json"))
}
