//! Unsaved work, stored and brought back — wired into the editor rather than tested in the store.
//!
//! Started as crash recovery (MDEDIT-54) and became the store for unsaved work generally
//! (MDEDIT-66). The difference is the lifecycle, not the storage: a stored copy now survives an
//! ordinary quit, is removed when its tab closes, and a *crash* is told apart by a marker in the
//! session file rather than by whether anything was left behind.
//!
//! `mdedit-session`'s own tests cover what the store keeps and refuses. These cover the wiring, which
//! is where this feature was actually broken: the snapshot rides the idle timer, and that timer used
//! to be scheduled only for documents large enough to be parsed in regions — so the buffers most
//! worth protecting, the small unsaved ones, were the exact buffers never snapshotted.
//!
//! What these do **not** cover is that scheduling. They call [`Editor::on_idle`] directly, because
//! the timer is set through an `ActiveEventLoop` that only winit can hand out — so a test here would
//! have passed against the broken build too. The scheduling is verified by hand on Windows: type,
//! kill the process, relaunch, and see the bytes come back. Anything below this line is the work the
//! timer does once it fires; that it fires at all is a manual check.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mdedit_app::SAMPLE;
use mdedit_app::clipboard::Clipboard;
use mdedit_app::editor::Editor;
use mdedit_app::file_icon::Icon;
use mdedit_app::tabs::{self, STRIP_HEIGHT};
use mdedit_app::toolbar::{self, Action};
use mdedit_document::Selection;
use mdedit_menu_win::Command;
use mdedit_offsets::ByteOffset;
use mdedit_session::Workspace;
use mdedit_session::snapshot::Store;
use tempfile::TempDir;

use crate::stub;
use stub::Grid;

/// An editor on one saved file, with its snapshots pointed at a temporary directory.
fn editor(dir: &TempDir, contents: &str) -> (Editor<Grid>, std::path::PathBuf) {
    let path = dir.path().join("notes.md");
    std::fs::write(&path, contents).unwrap();

    let mut workspace = Workspace::new();
    workspace.add(path.clone());
    let mut editor = Editor::with_workspace(workspace, Grid::new());
    editor.activate_saved_tab();
    editor.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));
    (editor, path)
}

fn type_into(editor: &mut Editor<Grid>, text: &str) {
    editor.insert_text(text);
}

/// The regression this file exists for.
///
/// A five-line note is under every threshold in the editor: it parses whole, it lays out in one
/// chunk, and it used to schedule no idle work at all. Nothing about it should stop a snapshot.
#[test]
fn a_small_document_is_snapshotted_too() {
    let dir = TempDir::new().unwrap();
    let (mut editor, path) = editor(&dir, "# Notes\n\nshort.\n");

    type_into(&mut editor, "UNSAVED");
    editor.on_idle();

    let (recovered, skipped) = Store::in_directory(dir.path().join("recovery")).read_all();
    assert!(skipped.is_empty(), "{skipped:?}");
    assert_eq!(recovered.len(), 1);
    assert!(recovered[0].text.contains("UNSAVED"), "{:?}", recovered[0]);
    assert_eq!(recovered[0].path.as_deref(), Some(path.as_path()));

    // And the file on disk is untouched — a snapshot is not a save.
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "# Notes\n\nshort.\n"
    );
}

/// An unmodified buffer has nothing to protect, and a snapshot of one would offer on the next start
/// to restore what is already on disk.
#[test]
fn an_unmodified_buffer_is_not_snapshotted() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = editor(&dir, "# Notes\n");

    editor.on_idle();

    let (recovered, _) = Store::in_directory(dir.path().join("recovery")).read_all();
    assert!(recovered.is_empty());
}

/// The lifecycle claim: work that reaches disk stops being recoverable work.
#[test]
fn saving_clears_the_snapshot() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = editor(&dir, "# Notes\n");

    type_into(&mut editor, "UNSAVED");
    editor.on_idle();
    assert_eq!(
        Store::in_directory(dir.path().join("recovery"))
            .read_all()
            .0
            .len(),
        1,
        "the snapshot has to exist before clearing it means anything"
    );

    editor.save();
    editor.on_idle();

    let (recovered, skipped) = Store::in_directory(dir.path().join("recovery")).read_all();
    assert!(recovered.is_empty(), "saved work needs no recovering");
    assert!(skipped.is_empty(), "{skipped:?}");
}

/// **Changed by MDEDIT-66.** A clean exit used to throw the stored copies away — that was how the
/// editor told a crash from an ordinary quit. It no longer does: unsaved work surviving a quit is
/// the whole point, and the clean-exit marker in the session file carries the signal instead.
#[test]
fn a_clean_exit_keeps_them() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = editor(&dir, "# Notes\n");

    type_into(&mut editor, "UNSAVED");
    editor.on_idle();

    let (kept, _) = Store::in_directory(dir.path().join("recovery")).read_all();
    assert_eq!(kept.len(), 1, "the edit should still be stored");
    assert!(kept[0].text.contains("UNSAVED"));
}

/// Closing a tab is where a document stops existing, so it is where its stored copy stops existing
/// too. Nothing did this before MDEDIT-66 — a leak that did not matter while every clean exit
/// cleared the lot, and matters a great deal now they are permanent.
#[test]
fn closing_a_tab_forgets_its_stored_copy() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = editor(&dir, "# Notes\n");

    type_into(&mut editor, "UNSAVED");
    editor.on_idle();
    assert_eq!(
        Store::in_directory(dir.path().join("recovery"))
            .read_all()
            .0
            .len(),
        1,
        "it has to be stored before removing it means anything"
    );

    editor.with_prompt(Box::new(AlwaysDiscard));
    assert!(editor.apply_command(mdedit_menu_win::Command::Close));

    let (kept, skipped) = Store::in_directory(dir.path().join("recovery")).read_all();
    assert!(kept.is_empty(), "the closed tab's copy should have gone");
    assert!(skipped.is_empty(), "and left nothing dangling: {skipped:?}");
}

/// Leaving the program leaves the work stored, and asks nothing on the way (MDEDIT-82). The prompt
/// here would answer Cancel to anything it were asked, which is what makes "asks nothing" the thing
/// being tested rather than "was answered agreeably".
#[test]
fn leaving_the_program_leaves_the_work_stored() {
    let dir = TempDir::new().unwrap();
    let (mut editor, path) = editor(&dir, "# Notes\n");
    type_into(&mut editor, "UNSAVED");
    editor.on_idle();

    editor.with_prompt(Box::new(AlwaysCancel));
    assert!(editor.may_close(), "closing the program closes it");

    let (kept, _) = Store::in_directory(dir.path().join("recovery")).read_all();
    assert_eq!(kept.len(), 1);
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "# Notes\n",
        "and must not have written anything"
    );
}

/// The whole point, end to end: what one editor loses, the next one gets back — modified, so the
/// ordinary unsaved-changes machinery protects it and the user decides whether to keep it.
#[test]
fn the_next_run_gets_the_unsaved_bytes_back() {
    let dir = TempDir::new().unwrap();
    let (mut crashed, path) = editor(&dir, "# Notes\n\nshort.\n");

    type_into(&mut crashed, "UNSAVED");
    crashed.on_idle();
    // No session written and no clean-exit marker: this is the crash.
    drop(crashed);

    let mut next = Editor::new("", Grid::new());
    next.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));
    next.restore_unsaved_work(false);

    assert!(
        next.document().to_string().contains("UNSAVED"),
        "the unsaved bytes did not come back"
    );
    assert!(
        next.workspace()
            .tabs()
            .iter()
            .any(|tab| tab.path() == Some(path.as_path()) && tab.is_modified()),
        "the recovered tab must be marked modified, or a save would look unnecessary"
    );
}

/// Recovery runs after the session has been restored, so the file is normally already open. Two tabs
/// on one file — one holding the recovered text, one holding what is on disk — is the most confusing
/// thing this feature could do.
///
/// It does not happen, because `Workspace::add` returns the existing tab for a path it already
/// holds. This pins that, since recovery depends on it: a change to `add` that dropped the dedupe
/// would break recovery in a way nothing in `mdedit-session` would notice.
#[test]
fn recovering_a_file_already_open_reuses_its_tab() {
    let dir = TempDir::new().unwrap();
    let (mut crashed, path) = editor(&dir, "# Notes\n\nshort.\n");
    type_into(&mut crashed, "UNSAVED");
    crashed.on_idle();
    drop(crashed);

    // The next run, as `main` builds it: the session reopens the tab, then recovery runs.
    let mut workspace = Workspace::new();
    workspace.add(path.clone());
    let mut next = Editor::with_workspace(workspace, Grid::new());
    next.activate_saved_tab();
    next.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));
    next.restore_unsaved_work(false);

    assert_eq!(next.workspace().tabs().len(), 1, "one file, one tab");
    assert!(next.document().to_string().contains("UNSAVED"));
}

/// The case with the most to lose: a buffer that was never saved anywhere has no path to identify
/// it, and no copy of it exists anywhere else at all.
#[test]
fn an_untitled_buffer_comes_back() {
    let dir = TempDir::new().unwrap();

    let mut crashed = Editor::new("", Grid::new());
    crashed.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));
    crashed.workspace_mut().add_untitled();
    let index = crashed.workspace().tabs().len() - 1;
    crashed.workspace_mut().activate(index).unwrap();
    type_into(&mut crashed, "never saved anywhere");
    crashed.on_idle();
    drop(crashed);

    let mut next = Editor::new("", Grid::new());
    next.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));
    next.restore_unsaved_work(false);

    assert!(next.document().to_string().contains("never saved anywhere"));
    assert!(
        next.workspace()
            .tabs()
            .iter()
            .any(|tab| tab.path().is_none() && tab.is_modified())
    );
}

/// Answers Discard to everything. For the per-tab close, which is the one place it is offered.
#[derive(Debug)]
struct AlwaysDiscard;

impl mdedit_app::prompt::UnsavedPrompt for AlwaysDiscard {
    fn ask(
        &mut self,
        _name: &str,
        _what: mdedit_app::prompt::Closing,
    ) -> mdedit_app::prompt::Unsaved {
        mdedit_app::prompt::Unsaved::Discard
    }
}

/// Refuses everything it is asked. Installed where the point is that it is **not** asked.
#[derive(Debug)]
struct AlwaysCancel;

impl mdedit_app::prompt::UnsavedPrompt for AlwaysCancel {
    fn ask(
        &mut self,
        _name: &str,
        _what: mdedit_app::prompt::Closing,
    ) -> mdedit_app::prompt::Unsaved {
        mdedit_app::prompt::Unsaved::Cancel
    }
}

/// Work that was saved is not unsaved work, so nothing keeps a copy of it — the store must not fill
/// up with documents that are safely on disk.
#[test]
fn saving_still_clears_the_stored_copy() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = editor(&dir, "# Notes\n");

    type_into(&mut editor, "UNSAVED");
    editor.on_idle();
    editor.save();
    editor.on_idle();

    let (kept, _) = Store::in_directory(dir.path().join("recovery")).read_all();
    assert!(kept.is_empty());
}

// ---- scratch buffers (MDEDIT-66 slice 2) ----

/// Records what it was asked about, and answers as told.
#[derive(Debug)]
struct Watching(
    std::rc::Rc<
        std::cell::RefCell<(
            Vec<mdedit_app::prompt::Closing>,
            mdedit_app::prompt::Unsaved,
        )>,
    >,
);

impl Watching {
    fn saying(answer: mdedit_app::prompt::Unsaved) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((
            Vec::new(),
            answer,
        ))))
    }

    fn share(&self) -> Self {
        Self(std::rc::Rc::clone(&self.0))
    }

    fn asked(&self) -> Vec<mdedit_app::prompt::Closing> {
        self.0.borrow().0.clone()
    }
}

impl mdedit_app::prompt::UnsavedPrompt for Watching {
    fn ask(
        &mut self,
        _name: &str,
        what: mdedit_app::prompt::Closing,
    ) -> mdedit_app::prompt::Unsaved {
        let mut state = self.0.borrow_mut();
        state.0.push(what);
        state.1
    }
}

/// An untitled tab nobody has typed into is not work, and must not fill the store with blanks.
#[test]
fn an_empty_scratch_buffer_is_not_stored() {
    let dir = TempDir::new().unwrap();
    let mut editor = Editor::new("", Grid::new());
    editor.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));

    let index = editor.workspace_mut().add_untitled();
    editor.workspace_mut().activate(index).unwrap();
    editor.on_idle();

    let (kept, _) = Store::in_directory(dir.path().join("recovery")).read_all();
    assert!(kept.is_empty(), "an empty scratch buffer is not work");
}

/// And typing into one makes it work, which is stored.
#[test]
fn a_scratch_buffer_with_anything_in_it_is_stored() {
    let dir = TempDir::new().unwrap();
    let mut editor = Editor::new("", Grid::new());
    editor.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));

    let index = editor.workspace_mut().add_untitled();
    editor.workspace_mut().activate(index).unwrap();
    type_into(&mut editor, "a thought");
    editor.on_idle();

    let (kept, _) = Store::in_directory(dir.path().join("recovery")).read_all();
    assert_eq!(kept.len(), 1);
    assert!(kept[0].path.is_none(), "it belongs to no file");
    assert!(kept[0].text.contains("a thought"));
}

/// Emptying one again takes it back out — the store follows the buffer rather than accumulating
/// every state it has been in.
#[test]
fn emptying_a_scratch_buffer_removes_its_stored_copy() {
    let dir = TempDir::new().unwrap();
    let mut editor = Editor::new("", Grid::new());
    editor.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));

    let index = editor.workspace_mut().add_untitled();
    editor.workspace_mut().activate(index).unwrap();
    type_into(&mut editor, "a thought");
    editor.on_idle();
    assert_eq!(
        Store::in_directory(dir.path().join("recovery"))
            .read_all()
            .0
            .len(),
        1
    );

    editor.select_all();
    editor.insert_text("");
    editor.on_idle();

    let (kept, _) = Store::in_directory(dir.path().join("recovery")).read_all();
    assert!(kept.is_empty());
}

/// Closing a scratch tab asks a different question from closing a file, because Save means
/// something different: there is nowhere to write it yet.
#[test]
fn closing_a_scratch_tab_asks_as_a_scratch_tab() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = editor(&dir, "# Notes\n");

    let prompt = Watching::saying(mdedit_app::prompt::Unsaved::Discard);
    editor.with_prompt(Box::new(prompt.share()));

    let index = editor.workspace_mut().add_untitled();
    editor.workspace_mut().activate(index).unwrap();
    type_into(&mut editor, "a thought");

    assert!(editor.apply_command(mdedit_menu_win::Command::Close));
    assert_eq!(prompt.asked(), vec![mdedit_app::prompt::Closing::Scratch]);
}

/// And closing a file tab still asks as a file.
#[test]
fn closing_a_file_tab_asks_as_a_file() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = editor(&dir, "# Notes\n");
    type_into(&mut editor, "EDITED");

    let prompt = Watching::saying(mdedit_app::prompt::Unsaved::Discard);
    editor.with_prompt(Box::new(prompt.share()));

    assert!(editor.apply_command(mdedit_menu_win::Command::Close));
    assert_eq!(prompt.asked(), vec![mdedit_app::prompt::Closing::File]);
}

/// The wart this slice fixes. Choosing Save on a scratch tab used to call `save`, which has no path,
/// declined silently, and left the tab refusing to close with only a line in the log to say why.
#[test]
fn save_on_a_scratch_tab_asks_where_to_put_it() {
    let dir = TempDir::new().unwrap();
    let target = dir.path().join("chosen.md");
    let (mut editor, _) = editor(&dir, "# Notes\n");
    editor.with_prompt(Box::new(Watching::saying(
        mdedit_app::prompt::Unsaved::Save,
    )));

    let chosen = target.clone();
    editor.with_file_picker(Box::new(move |_| Some(chosen.clone())));

    let index = editor.workspace_mut().add_untitled();
    editor.workspace_mut().activate(index).unwrap();
    type_into(&mut editor, "a thought");

    assert!(
        editor.apply_command(mdedit_menu_win::Command::Close),
        "with somewhere to put it, the tab should close"
    );
    assert!(
        std::fs::read_to_string(&target)
            .unwrap()
            .contains("a thought"),
        "and the text should be where the picker said"
    );
}

/// Declining the location leaves the tab open with its text, rather than closing over it.
#[test]
fn declining_the_location_keeps_the_scratch_tab() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = editor(&dir, "# Notes\n");
    editor.with_prompt(Box::new(Watching::saying(
        mdedit_app::prompt::Unsaved::Save,
    )));
    // The default picker declines.

    let index = editor.workspace_mut().add_untitled();
    editor.workspace_mut().activate(index).unwrap();
    type_into(&mut editor, "a thought");
    let before = editor.workspace().tabs().len();

    assert!(!editor.apply_command(mdedit_menu_win::Command::Close));
    assert_eq!(editor.workspace().tabs().len(), before);
}

/// Scratch buffers come back in the order they were first stored, so a run with several of them is
/// not a lucky dip.
#[test]
fn scratch_buffers_come_back_in_a_stable_order() {
    let dir = TempDir::new().unwrap();
    let mut editor = Editor::new("", Grid::new());
    editor.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));

    for text in ["first thought", "second thought", "third thought"] {
        let index = editor.workspace_mut().add_untitled();
        editor.workspace_mut().activate(index).unwrap();
        type_into(&mut editor, text);
        editor.on_idle();
    }
    drop(editor);

    let mut next = Editor::new("", Grid::new());
    next.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));
    next.restore_unsaved_work(true);

    let texts: Vec<String> = next
        .workspace()
        .tabs()
        .iter()
        .filter_map(mdedit_session::Tab::open)
        .map(|open| open.document.to_string())
        .collect();
    assert_eq!(texts.len(), 3, "{texts:?}");
    assert!(texts[0].contains("first"), "{texts:?}");
    assert!(texts[1].contains("second"), "{texts:?}");
    assert!(texts[2].contains("third"), "{texts:?}");
}

// ---- restoring over a file that moved (MDEDIT-66 slice 3) ----

/// Answers the file-changed question as told, and counts the asking.
#[derive(Debug)]
struct Conflicted(std::rc::Rc<std::cell::RefCell<(usize, mdedit_app::prompt::Conflict)>>);

impl Conflicted {
    fn saying(answer: mdedit_app::prompt::Conflict) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((0, answer))))
    }

    fn share(&self) -> Self {
        Self(std::rc::Rc::clone(&self.0))
    }

    fn asked(&self) -> usize {
        self.0.borrow().0
    }
}

impl mdedit_app::prompt::ConflictPrompt for Conflicted {
    fn ask(
        &mut self,
        _name: &str,
        _why: mdedit_app::prompt::Conflicting,
    ) -> mdedit_app::prompt::Conflict {
        let mut state = self.0.borrow_mut();
        state.0 += 1;
        state.1
    }
}

/// Stores an edit to `path`, then hands back a fresh editor ready to restore it.
fn stored_edit(dir: &TempDir, contents: &str) -> std::path::PathBuf {
    let path = dir.path().join("notes.md");
    std::fs::write(&path, contents).unwrap();

    let mut workspace = Workspace::new();
    workspace.add(path.clone());
    let mut editor = Editor::with_workspace(workspace, Grid::new());
    editor.activate_saved_tab();
    editor.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));
    editor.insert_text("MY EDIT");
    editor.on_idle();
    path
}

fn restoring(dir: &TempDir, conflict: &Conflicted) -> Editor<Grid> {
    let mut editor = Editor::new("", Grid::new());
    editor.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));
    editor.with_conflict_prompt(Box::new(conflict.share()));
    editor
}

/// The ordinary case: nothing else touched the file, so nothing is asked.
#[test]
fn an_unchanged_file_restores_without_asking() {
    let dir = TempDir::new().unwrap();
    stored_edit(&dir, "# Notes\n");

    let conflict = Conflicted::saying(mdedit_app::prompt::Conflict::Reload);
    let mut editor = restoring(&dir, &conflict);
    editor.restore_unsaved_work(true);

    assert_eq!(conflict.asked(), 0, "there was no conflict to ask about");
    assert!(editor.document().to_string().contains("MY EDIT"));
}

/// The case this slice exists for. Reinstating silently would put an edit back on top of whatever
/// else wrote the file.
#[test]
fn a_file_that_changed_underneath_is_asked_about() {
    let dir = TempDir::new().unwrap();
    let path = stored_edit(&dir, "# Notes\n");

    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&path, "# Notes\n\nsomething else wrote this\n").unwrap();

    let conflict = Conflicted::saying(mdedit_app::prompt::Conflict::Cancel);
    let mut editor = restoring(&dir, &conflict);
    editor.restore_unsaved_work(true);

    assert_eq!(conflict.asked(), 1);
    assert!(
        editor.document().to_string().contains("MY EDIT"),
        "Cancel means keep mine, which is what restoring is"
    );
}

/// MDEDIT-100, and the other order — the one that loses work.
///
/// Every test around this one rewrites the file *after* the snapshot was taken, which is why the
/// defect was invisible to the suite. Do it before, which is precisely the gap MDEDIT-55 acknowledges
/// — a file rewritten while the window stays focused — and the store used to record what the file
/// looked like at snapshot time rather than what the buffer had been built on. The manifest then
/// agreed with the *new* disk state, the next launch called it unchanged, and a stale edit went back
/// on top of somebody else's write with no question asked.
#[test]
fn a_file_rewritten_before_the_snapshot_is_still_asked_about() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("notes.md");
    std::fs::write(&path, "# Notes\n").unwrap();

    let mut workspace = Workspace::new();
    workspace.add(path.clone());
    let mut editor = Editor::with_workspace(workspace, Grid::new());
    editor.activate_saved_tab();
    editor.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));
    editor.insert_text("MY EDIT");

    // Something else writes the file with the window still up, before the idle tick fires.
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&path, "# Notes\n\nsomething else wrote this\n").unwrap();
    editor.on_idle();
    drop(editor);

    let conflict = Conflicted::saying(mdedit_app::prompt::Conflict::Cancel);
    let mut editor = restoring(&dir, &conflict);
    editor.restore_unsaved_work(true);

    assert_eq!(
        conflict.asked(),
        1,
        "the stored text was built on bytes the file no longer holds"
    );
}

/// Choosing the file drops the stored edit — and drops it *for good*, or the same question would be
/// asked on every launch from now on.
#[test]
fn choosing_the_file_discards_the_stored_edit_for_good() {
    let dir = TempDir::new().unwrap();
    let path = stored_edit(&dir, "# Notes\n");

    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&path, "# Notes\n\nsomething else wrote this\n").unwrap();

    let conflict = Conflicted::saying(mdedit_app::prompt::Conflict::Reload);
    let mut editor = restoring(&dir, &conflict);
    editor.restore_unsaved_work(true);

    assert!(
        !editor.document().to_string().contains("MY EDIT"),
        "the stored edit should not have been put back"
    );

    let (left, _) = Store::in_directory(dir.path().join("recovery")).read_all();
    assert!(
        left.is_empty(),
        "and it should be gone, or every launch asks again"
    );
}

/// A scratch buffer has no file to conflict with, so it is never asked about however long it has
/// been sitting there.
#[test]
fn a_scratch_buffer_is_never_asked_about() {
    let dir = TempDir::new().unwrap();
    let mut editor = Editor::new("", Grid::new());
    editor.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));
    let index = editor.workspace_mut().add_untitled();
    editor.workspace_mut().activate(index).unwrap();
    type_into(&mut editor, "a thought");
    editor.on_idle();
    drop(editor);

    let conflict = Conflicted::saying(mdedit_app::prompt::Conflict::Reload);
    let mut next = restoring(&dir, &conflict);
    next.restore_unsaved_work(true);

    assert_eq!(conflict.asked(), 0);
    assert!(next.document().to_string().contains("a thought"));
}

/// A file deleted since is not a conflict: the stored text is then the only copy of itself, and it
/// comes back as a scratch buffer rather than being argued about.
#[test]
fn a_deleted_file_is_not_a_conflict() {
    let dir = TempDir::new().unwrap();
    let path = stored_edit(&dir, "# Notes\n");
    std::fs::remove_file(&path).unwrap();

    let conflict = Conflicted::saying(mdedit_app::prompt::Conflict::Reload);
    let mut editor = restoring(&dir, &conflict);
    editor.restore_unsaved_work(true);

    assert_eq!(conflict.asked(), 0, "there is nothing to conflict with");
    assert!(editor.document().to_string().contains("MY EDIT"));
}

/// A copy stored by a build older than the stamp has nothing to compare against. Restoring it is
/// right: refusing would lose work over a missing field.
#[test]
fn a_copy_with_no_stamp_is_restored() {
    let dir = TempDir::new().unwrap();
    let recovery = dir.path().join("recovery");
    let path = dir.path().join("notes.md");
    std::fs::write(&path, "# Notes\n").unwrap();
    std::fs::create_dir_all(&recovery).unwrap();
    std::fs::write(recovery.join("1.snapshot"), "AN OLD EDIT\n").unwrap();
    std::fs::write(
        recovery.join("manifest.json"),
        format!(
            r#"{{"entries":[{{"id":1,"path":"{}"}}]}}"#,
            // Windows separators need escaping for JSON.
            path.display().to_string().replace('\\', "\\\\")
        ),
    )
    .unwrap();

    let conflict = Conflicted::saying(mdedit_app::prompt::Conflict::Reload);
    let mut editor = restoring(&dir, &conflict);
    editor.restore_unsaved_work(true);

    assert_eq!(conflict.asked(), 0);
    assert!(editor.document().to_string().contains("AN OLD EDIT"));
}

// ---------------------------------------------------------------------------
// The default, which is nowhere (MDEDIT-68).
// ---------------------------------------------------------------------------

/// **The bug this whole file could not see.** Every test above installs a store, so none of them
/// noticed that an editor *given* no store used to reach for the real one — and then filled the
/// developer's own recovery directory with test fixtures, which MDEDIT-66 dutifully restored into
/// their editor on the next launch. It was found by launching the editor and reading a tab.
///
/// Asserted on the default rather than by inspecting the user's directory, because a test that reads
/// `%LOCALAPPDATA%` passes on a machine which has never run the editor, and is then no test at all.
#[test]
fn an_editor_nobody_gave_a_store_writes_nowhere() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("notes.md");
    std::fs::write(&path, "# Notes\n").unwrap();

    let mut workspace = Workspace::new();
    workspace.add(path);
    let mut editor = Editor::with_workspace(workspace, Grid::new());
    editor.activate_saved_tab();
    // Deliberately no `with_snapshot_store`. This is the shape of every test in every other file.

    editor.insert_text("unsaved work nobody asked to keep");
    editor.on_idle();

    assert!(
        !editor.stores_unsaved_work(),
        "an editor built without a store must not have gone and found one"
    );
}

/// And the seam still works, which is what makes the above a fix rather than a removal.
#[test]
fn an_editor_given_a_store_uses_it() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = editor(&dir, "# Notes\n");

    assert!(editor.stores_unsaved_work());
    editor.insert_text("x");
    editor.on_idle();

    assert!(
        dir.path().join("recovery").join("manifest.json").exists(),
        "the store it was given should have been written to"
    );
}

// ---- MDEDIT-247: the timer is armed by what is owed, not by the keyboard ----

/// Drawn, so the toolbar is there to click, and quiet, so that what follows is what arms it.
fn settled(dir: &TempDir, contents: &str) -> (Editor<Grid>, std::path::PathBuf) {
    let (mut editor, path) = editor(dir, contents);
    let _ = editor.build_frame(1200.0, 700.0, 1.0);
    idle(&mut editor);
    assert_eq!(editor.wake_after_event(), None, "an idle editor");
    (editor, path)
}

/// Runs the loop until it has nothing left to wake for, which must not take for ever.
fn idle(editor: &mut Editor<Grid>) {
    for _ in 0..3 {
        match editor.wake_after_event() {
            Some(at) => {
                editor.fire_due(at);
            }
            None => return,
        }
    }
    panic!("the idle beat keeps re-arming itself");
}

fn stored(dir: &TempDir) -> Vec<String> {
    let (recovered, _) = Store::in_directory(dir.path().join("recovery")).read_all();
    recovered.into_iter().map(|entry| entry.text).collect()
}

fn paste(editor: &mut Editor<Grid>, text: &str) {
    editor.with_clipboard(Box::new(Holds(text.to_owned())));
    assert!(editor.apply_command(Command::Paste));
}

struct Holds(String);

impl Clipboard for Holds {
    fn read(&mut self) -> Option<String> {
        Some(self.0.clone())
    }

    fn write(&mut self, _: &str) {}
}

fn click_button(editor: &mut Editor<Grid>, action: Action) {
    let button = editor
        .toolbar_buttons()
        .iter()
        .find(|button| button.action == action)
        .copied()
        .expect("on the bar");
    editor.click(button.x + button.width / 2.0, toolbar::HEIGHT / 2.0);
}

#[test]
fn a_menu_paste_is_stored_without_a_key() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = settled(&dir, "notes\n");

    paste(&mut editor, "PASTED ");

    assert!(editor.wake_after_event().is_some());
    idle(&mut editor);
    assert_eq!(stored(&dir), ["PASTED notes\n"]);
}

#[test]
fn a_toolbar_format_is_stored_without_a_key() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = settled(&dir, "notes\n");

    click_button(&mut editor, Action::Bold);

    assert!(editor.wake_after_event().is_some());
    idle(&mut editor);
    assert_eq!(stored(&dir), [editor.document().to_string()]);
    assert!(stored(&dir)[0].contains("**"));
}

#[test]
fn a_table_edit_is_stored_without_a_key() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = settled(&dir, "| a |\n|---|\n| b |\n");
    editor
        .document_mut()
        .set_selection(Selection::caret(ByteOffset::new(14)));

    assert!(editor.perform(Action::RowBelow));

    assert!(editor.wake_after_event().is_some());
    idle(&mut editor);
    assert_eq!(stored(&dir), [editor.document().to_string()]);
}

#[test]
fn an_input_method_commit_is_stored_without_a_key() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = settled(&dir, "notes\n");

    assert!(editor.handle_ime(winit::event::Ime::Commit("\u{6c49}".to_owned())));

    assert!(editor.wake_after_event().is_some());
    idle(&mut editor);
    assert_eq!(stored(&dir), ["\u{6c49}notes\n"]);
}

/// The word count, the strict check and the whole re-parse wait on the same beat.
#[test]
fn a_mouse_edit_is_owed_the_beat_with_nowhere_to_store_it() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("notes.md");
    std::fs::write(&path, "notes\n").unwrap();
    let mut workspace = Workspace::new();
    workspace.add(path);
    let mut editor = Editor::with_workspace(workspace, Grid::new());
    editor.activate_saved_tab();
    let _ = editor.build_frame(1200.0, 700.0, 1.0);
    assert_eq!(editor.wake_after_event(), None);

    paste(&mut editor, "word ");

    assert!(editor.wake_after_event().is_some());
    idle(&mut editor);
}

/// The built-in sample has no tab, and its word count goes stale all the same.
#[test]
fn a_mouse_edit_with_no_tab_is_owed_the_beat() {
    let mut editor = Editor::new("sample", Grid::new());
    let _ = editor.build_frame(1200.0, 700.0, 1.0);

    paste(&mut editor, "word ");

    assert!(editor.wake_after_event().is_some());
    idle(&mut editor);
}

#[test]
fn an_edit_in_a_tab_no_longer_showing_is_stored() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = settled(&dir, "notes\n");

    paste(&mut editor, "PASTED ");
    assert!(editor.apply_command(Command::New));
    idle(&mut editor);

    assert_eq!(stored(&dir), ["PASTED notes\n"]);
}

#[test]
fn a_menu_save_removes_the_copy_at_once() {
    let dir = TempDir::new().unwrap();
    let (mut editor, path) = settled(&dir, "notes\n");
    paste(&mut editor, "PASTED ");
    idle(&mut editor);
    assert_eq!(stored(&dir).len(), 1);

    editor.apply_command(Command::Save);

    assert_eq!(stored(&dir), [""; 0]);
    assert_eq!(std::fs::read_to_string(path).unwrap(), "PASTED notes\n");
}

#[test]
fn save_all_and_save_as_remove_the_copy_at_once() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = settled(&dir, "notes\n");
    paste(&mut editor, "PASTED ");
    idle(&mut editor);
    editor.apply_command(Command::SaveAll);
    assert_eq!(stored(&dir), [""; 0]);

    paste(&mut editor, "MORE ");
    idle(&mut editor);
    assert_eq!(stored(&dir).len(), 1);
    assert!(editor.save_as(&dir.path().join("elsewhere.md")));
    assert_eq!(stored(&dir), [""; 0]);
}

/// UTF-8 text the chosen encoding cannot hold is refused at the save.
#[test]
fn a_failed_save_keeps_the_copy() {
    let dir = TempDir::new().unwrap();
    let (mut editor, path) = settled(&dir, "notes\n");
    paste(&mut editor, "\u{6c49}");
    idle(&mut editor);
    let latin = mdedit_file::choices()
        .iter()
        .position(|choice| choice.label.contains("1252"))
        .unwrap();
    assert!(editor.apply_command(Command::SaveWith(latin)));

    editor.apply_command(Command::Save);

    assert_eq!(std::fs::read_to_string(path).unwrap(), "notes\n");
    assert_eq!(stored(&dir), ["\u{6c49}notes\n"]);
}

#[test]
fn a_copy_that_cannot_be_written_does_not_wake_the_editor_for_ever() {
    let dir = TempDir::new().unwrap();
    // A file where the directory should be.
    std::fs::write(dir.path().join("recovery"), "").unwrap();
    let (mut editor, _) = settled(&dir, "notes\n");

    paste(&mut editor, "ONE ");
    idle(&mut editor);
    assert_eq!(editor.wake_after_event(), None);

    paste(&mut editor, "TWO ");
    assert!(editor.wake_after_event().is_some(), "the next edit retries");
    std::fs::remove_file(dir.path().join("recovery")).unwrap();
    idle(&mut editor);
    assert_eq!(stored(&dir).len(), 1);
}

/// Two stored copies, so removing one has a manifest to rewrite, and a directory in its way.
#[test]
fn a_copy_that_cannot_be_removed_is_tried_again_and_then_left() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = settled(&dir, "notes\n");
    paste(&mut editor, "ONE ");
    assert!(editor.apply_command(Command::New));
    paste(&mut editor, "scratch");
    idle(&mut editor);
    assert!(editor.apply_chord("\t", false));
    idle(&mut editor);
    let blocker = dir.path().join("recovery").join("manifest.tmp");
    std::fs::create_dir(&blocker).unwrap();

    editor.apply_command(Command::Save);

    assert!(editor.wake_after_event().is_some(), "a removal is owed");
    idle(&mut editor);
    assert_eq!(editor.wake_after_event(), None);

    // A key press arms the beat, and the beat tries once more.
    std::fs::remove_dir(&blocker).unwrap();
    editor.schedule_reconcile();
    idle(&mut editor);
    let (recovered, skipped) = Store::in_directory(dir.path().join("recovery")).read_all();
    assert_eq!(recovered.len(), 1);
    assert_eq!(
        skipped, [""; 0],
        "the manifest no longer lists the saved tab"
    );
}

#[test]
fn a_pending_beat_is_not_pushed_out() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = settled(&dir, "notes\n");
    paste(&mut editor, "ONE ");
    let first = editor.wake_after_event().unwrap();

    std::thread::sleep(std::time::Duration::from_millis(5));
    paste(&mut editor, "TWO ");

    assert_eq!(editor.wake_after_event(), Some(first));
}

/// The beat has never seen this tab, and it is not the one showing when the loop next looks.
#[test]
fn a_tab_made_and_left_between_two_beats_is_stored() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = settled(&dir, "notes\n");

    assert!(editor.apply_command(Command::New));
    paste(&mut editor, "scratch");
    assert!(editor.apply_command(Command::New));
    idle(&mut editor);

    assert_eq!(stored(&dir), ["scratch"]);
}

/// Deleting the file changes no byte of the buffer, which is now the only copy.
#[test]
fn a_buffer_whose_file_was_deleted_is_stored() {
    let dir = TempDir::new().unwrap();
    let (mut editor, path) = settled(&dir, "notes\n");
    paste(&mut editor, "PASTED ");
    editor.apply_command(Command::Save);
    idle(&mut editor);
    assert_eq!(stored(&dir), [""; 0]);

    std::fs::remove_file(path).unwrap();
    editor.check_disk();
    idle(&mut editor);

    assert_eq!(stored(&dir), ["PASTED notes\n"]);
}

/// Ids start again each run, so what is stored under a clean tab's id may be some other buffer's.
#[test]
fn saving_a_clean_tab_leaves_another_buffers_copy_alone() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = settled(&dir, "notes\n");
    let id = editor.workspace().tabs()[0].snapshot_id();
    Store::in_directory(dir.path().join("recovery"))
        .write(id, None, None, "another buffer")
        .unwrap();

    editor.apply_command(Command::Save);

    assert_eq!(stored(&dir), ["another buffer"]);
}

/// A leading U+FEFF is written as a byte order mark and read back as one, so the buffer still
/// differs from what the file says and its copy stays.
#[test]
fn a_save_that_leaves_the_tab_modified_keeps_the_copy() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = settled(&dir, "notes\n");
    paste(&mut editor, "\u{feff}");
    idle(&mut editor);

    editor.apply_command(Command::Save);

    assert!(editor.is_modified(), "the premise");
    assert_eq!(stored(&dir), ["\u{feff}notes\n"]);
}

#[test]
fn a_file_never_edited_and_then_deleted_is_stored() {
    let dir = TempDir::new().unwrap();
    let (mut editor, path) = settled(&dir, "notes\n");

    std::fs::remove_file(path).unwrap();
    editor.check_disk();
    idle(&mut editor);

    assert_eq!(stored(&dir), ["notes\n"]);
}

/// Validate, from the menu, checks the edit and leaves the whole-document parse still owed.
#[test]
fn a_part_parsed_document_is_owed_the_beat_after_it_has_been_checked() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("long.md");
    std::fs::write(&path, "a line of prose\n\n".repeat(2000)).unwrap();
    let mut workspace = Workspace::new();
    workspace.add(path);
    let mut editor = Editor::with_workspace(workspace, Grid::new());
    editor.activate_saved_tab();

    paste(&mut editor, "word ");
    editor.apply_command(Command::Validate);
    assert!(editor.document().is_scoped(), "the premise");

    assert!(editor.wake_after_event().is_some());
    idle(&mut editor);
    assert!(!editor.document().is_scoped());
}

// ---- the number a copy is stored under, across launches (MDEDIT-252) ----

/// A launch in `main`'s order: the files opened, then whatever the store holds.
fn launch(dir: &TempDir, files: &[&std::path::Path], conflict: &Conflicted) -> Editor<Grid> {
    let mut workspace = Workspace::new();
    for file in files {
        workspace.add(file.to_path_buf());
    }
    let mut editor = Editor::with_workspace(workspace, Grid::new());
    editor.activate_saved_tab();
    editor.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));
    editor.with_conflict_prompt(Box::new(conflict.share()));
    editor.restore_unsaved_work(true);
    editor
}

fn unasked() -> Conflicted {
    Conflicted::saying(mdedit_app::prompt::Conflict::Cancel)
}

fn file(dir: &TempDir, name: &str) -> std::path::PathBuf {
    let path = dir.path().join(name);
    std::fs::write(&path, "on disk\n").unwrap();
    path
}

fn new_tab(editor: &mut Editor<Grid>, text: &str) {
    assert!(editor.apply_command(Command::New));
    type_into(editor, text);
}

/// The text of every tab holding unsaved work, in strip order.
fn unsaved(editor: &Editor<Grid>) -> Vec<String> {
    editor
        .workspace()
        .tabs()
        .iter()
        .filter(|tab| tab.is_modified())
        .filter_map(mdedit_session::Tab::open)
        .map(|open| open.document.to_string())
        .collect()
}

fn numbers(editor: &Editor<Grid>) -> Vec<u64> {
    let tabs = editor.workspace().tabs();
    tabs.iter().map(mdedit_session::Tab::snapshot_id).collect()
}

/// A store as an earlier run left it: each entry's number, file, text and age in seconds.
fn left_behind(dir: &TempDir, copies: &[(u64, Option<&std::path::Path>, &str, u64)]) {
    let recovery = dir.path().join("recovery");
    std::fs::create_dir_all(&recovery).unwrap();
    let entries: Vec<String> = copies
        .iter()
        .map(|&(id, path, text, age)| {
            let snapshot = recovery.join(format!("{id}.snapshot"));
            std::fs::write(&snapshot, text).unwrap();
            let at = std::time::SystemTime::UNIX_EPOCH
                + std::time::Duration::from_secs(1_000_000_000 - age);
            let handle = std::fs::File::options().write(true).open(&snapshot);
            handle.unwrap().set_modified(at).unwrap();
            entry(id, path)
        })
        .collect();
    manifest(dir, &entries);
}

fn entry(id: u64, path: Option<&std::path::Path>) -> String {
    match path {
        Some(path) => {
            let path = path.display().to_string().replace('\\', "\\\\");
            format!(r#"{{"id":{id},"path":"{path}"}}"#)
        }
        None => format!(r#"{{"id":{id}}}"#),
    }
}

fn manifest(dir: &TempDir, entries: &[String]) {
    let json = format!(r#"{{"entries":[{}]}}"#, entries.join(","));
    std::fs::create_dir_all(dir.path().join("recovery")).unwrap();
    std::fs::write(dir.path().join("recovery").join("manifest.json"), json).unwrap();
}

fn snapshot_file(dir: &TempDir, id: u64) -> Option<String> {
    let snapshot = dir.path().join("recovery").join(format!("{id}.snapshot"));
    std::fs::read_to_string(snapshot).ok()
}

fn snapshot_files(dir: &TempDir) -> usize {
    std::fs::read_dir(dir.path().join("recovery"))
        .unwrap()
        .filter(|file| {
            let path = file.as_ref().unwrap().path();
            path.extension().is_some_and(|ext| ext == "snapshot")
        })
        .count()
}

#[test]
fn a_restored_tab_that_is_saved_leaves_nothing_to_restore() {
    let dir = TempDir::new().unwrap();
    let path = file(&dir, "notes.md");
    let mut first = launch(&dir, &[&path], &unasked());
    type_into(&mut first, "UNSAVED ");
    first.on_idle();
    drop(first);

    let mut second = launch(&dir, &[&path], &unasked());
    second.apply_command(Command::Save);
    drop(second);

    let conflict = unasked();
    let third = launch(&dir, &[&path], &conflict);
    assert_eq!(conflict.asked(), 0);
    assert_eq!(unsaved(&third), [""; 0]);
    assert_eq!(stored(&dir), [""; 0]);
}

#[test]
fn a_restored_untitled_tab_that_is_closed_stays_closed() {
    let dir = TempDir::new().unwrap();
    let mut first = launch(&dir, &[], &unasked());
    new_tab(&mut first, "a thought");
    first.on_idle();
    drop(first);

    let mut second = launch(&dir, &[], &unasked());
    assert_eq!(unsaved(&second), ["a thought"]);
    second.with_prompt(Box::new(AlwaysDiscard));
    assert!(second.apply_command(Command::Close));
    drop(second);

    assert_eq!(unsaved(&launch(&dir, &[], &unasked())), [""; 0]);
}

/// Each file's copy is stored under the number the other file's tab is given this time.
#[test]
fn two_tabs_whose_numbers_swapped_keep_both_texts_whenever_the_editor_is_killed() {
    for writes in [0, 1, 2] {
        let dir = TempDir::new().unwrap();
        let (a, b) = (file(&dir, "a.md"), file(&dir, "b.md"));
        let mut first = launch(&dir, &[&b, &a], &unasked());
        type_into(&mut first, "B ");
        assert!(first.show_tab(1));
        type_into(&mut first, "A ");
        first.on_idle();
        drop(first);

        let mut second = launch(&dir, &[&a, &b], &unasked());
        if writes == 1 {
            // Every write but the first tab's fails.
            let next = numbers(&second)[1];
            let block = dir.path().join("recovery").join(format!("{next}.tmp"));
            std::fs::create_dir(block).unwrap();
        }
        if writes > 0 {
            second.on_idle();
        }
        drop(second);

        let third = launch(&dir, &[&a, &b], &unasked());
        assert_eq!(
            unsaved(&third),
            ["A on disk\n", "B on disk\n"],
            "{writes} writes"
        );
    }
}

/// Nothing says what the file beside the manifest belongs to, and it is still not written over.
#[test]
fn a_new_tab_never_takes_the_number_of_a_file_already_there() {
    for manifest in [None, Some("{not json"), Some(r#"{"entries":[]}"#)] {
        let dir = TempDir::new().unwrap();
        left_behind(&dir, &[(1, None, "orphan", 0)]);
        let listing = dir.path().join("recovery").join("manifest.json");
        match manifest {
            Some(json) => std::fs::write(listing, json).unwrap(),
            None => std::fs::remove_file(listing).unwrap(),
        }
        let path = file(&dir, "notes.md");

        let mut editor = launch(&dir, &[&path], &unasked());
        type_into(&mut editor, "NEW ");
        editor.on_idle();

        assert_eq!(snapshot_file(&dir, 1).as_deref(), Some("orphan"));
        assert_ne!(numbers(&editor), [1]);
    }
}

#[test]
fn hostile_numbers_in_the_manifest_hand_no_number_out_twice() {
    let dir = TempDir::new().unwrap();
    left_behind(
        &dir,
        &[
            (u64::MAX, None, "most", 0),
            (0, None, "least", 0),
            (2, None, "twice", 0),
            (2, None, "twice", 0),
        ],
    );

    let mut editor = launch(&dir, &[], &unasked());
    assert_eq!(unsaved(&editor), ["most", "least", "twice"]);
    for text in ["one", "two", "three"] {
        new_tab(&mut editor, text);
    }

    let mut all = numbers(&editor);
    assert_eq!(all[..3], [u64::MAX, 0, 2]);
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), 6);
}

/// The text a restore puts back is rewritten once, under the number it had, with where the tab's
/// file now stands, so an answered question is not asked again.
#[test]
fn an_answered_conflict_is_not_asked_again() {
    let dir = TempDir::new().unwrap();
    let path = stored_edit(&dir, "# Notes\n");
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&path, "something else wrote this\n").unwrap();

    let mut second = launch(&dir, &[&path], &unasked());
    idle(&mut second);
    assert_eq!(snapshot_files(&dir), 1);
    drop(second);

    let conflict = unasked();
    let third = launch(&dir, &[&path], &conflict);
    assert_eq!(conflict.asked(), 0);
    assert_eq!(unsaved(&third), ["# MY EDITNotes\n"]);
}

#[test]
fn a_file_that_has_gone_is_not_reported_again() {
    let dir = TempDir::new().unwrap();
    let path = stored_edit(&dir, "# Notes\n");
    std::fs::remove_file(&path).unwrap();

    let mut second = launch(&dir, &[], &unasked());
    idle(&mut second);
    drop(second);

    let (recovered, skipped) = Store::in_directory(dir.path().join("recovery")).read_all();
    assert_eq!(skipped, [""; 0]);
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].path, None);
}

#[test]
fn the_newest_of_several_copies_goes_into_the_file_tab() {
    let dir = TempDir::new().unwrap();
    let path = file(&dir, "notes.md");
    let at = Some(path.as_path());
    left_behind(
        &dir,
        &[
            (1, at, "older", 20),
            (2, at, "newest", 0),
            (3, at, "newest", 10),
            (4, at, "older", 30),
        ],
    );

    let mut editor = launch(&dir, &[&path], &unasked());

    let tabs = editor.workspace().tabs();
    assert_eq!(tabs.len(), 2);
    assert_eq!(tabs[0].path(), at);
    assert_eq!(tabs[1].path(), None);
    assert_eq!(unsaved(&editor), ["newest", "older"]);
    assert_eq!(numbers(&editor), [2, 1]);
    assert_eq!(snapshot_files(&dir), 2, "identical copies are removed");
    idle(&mut editor);
    assert_eq!(stored(&dir).len(), 2);
}

#[test]
fn a_tie_between_two_copies_goes_to_the_later_entry() {
    let dir = TempDir::new().unwrap();
    let path = file(&dir, "notes.md");
    let at = Some(path.as_path());
    left_behind(&dir, &[(1, at, "earlier", 0), (2, at, "later", 0)]);

    let editor = launch(&dir, &[&path], &unasked());

    assert_eq!(unsaved(&editor), ["later", "earlier"]);
}

#[test]
fn a_changed_file_is_asked_about_once_and_declining_removes_copies_of_that_text() {
    let dir = TempDir::new().unwrap();
    let path = file(&dir, "notes.md");
    left_behind(&dir, &[]);
    let mut store = Store::in_directory(dir.path().join("recovery"));
    let stale = Some(mdedit_file::Stamp::from_parts(Some(1), 1));
    store.write(1, Some(&path), stale, "declined").unwrap();
    store.write(2, Some(&path), stale, "declined").unwrap();

    let conflict = Conflicted::saying(mdedit_app::prompt::Conflict::Reload);
    let editor = launch(&dir, &[&path], &conflict);

    assert_eq!(conflict.asked(), 1);
    assert_eq!(unsaved(&editor), [""; 0]);
    assert_eq!(snapshot_files(&dir), 0);
}

#[test]
fn an_entry_whose_file_is_missing_is_dropped() {
    let dir = TempDir::new().unwrap();
    manifest(&dir, &[entry(9, None)]);

    let mut editor = launch(&dir, &[], &unasked());
    new_tab(&mut editor, "new");
    editor.on_idle();

    let (recovered, skipped) = Store::in_directory(dir.path().join("recovery")).read_all();
    assert_eq!(skipped, [""; 0]);
    assert_eq!(recovered.len(), 1);
}

#[test]
fn a_skipped_copy_keeps_its_file_its_entry_and_its_number() {
    let dir = TempDir::new().unwrap();
    let recovery = dir.path().join("recovery");
    left_behind(
        &dir,
        &[
            (1, Some(std::path::Path::new("relative.md")), "refused", 0),
            (2, None, "", 0),
            (4, Some(std::path::Path::new("elsewhere.md")), "", 0),
        ],
    );
    std::fs::write(recovery.join("2.snapshot"), [0xff, 0xfe]).unwrap();
    // Refused and with no file: only the manifest says its number is taken.
    std::fs::remove_file(recovery.join("4.snapshot")).unwrap();
    let path = file(&dir, "notes.md");

    let mut editor = launch(&dir, &[&path], &unasked());
    type_into(&mut editor, "NEW ");
    new_tab(&mut editor, "another");
    editor.on_idle();
    editor.apply_command(Command::Save);

    assert!(!numbers(&editor).contains(&4), "{:?}", numbers(&editor));
    assert_eq!(snapshot_file(&dir, 1).as_deref(), Some("refused"));
    assert_eq!(
        std::fs::read(recovery.join("2.snapshot")).unwrap(),
        [0xff, 0xfe]
    );
    let listed = std::fs::read_to_string(recovery.join("manifest.json")).unwrap();
    assert!(listed.contains("relative.md"), "{listed}");
    assert!(listed.contains("\"id\": 2"), "{listed}");
}

/// A file that cannot be read as text leaves its copy to an untitled tab, under the same number.
#[test]
fn a_copy_whose_file_will_not_open_keeps_its_number() {
    let dir = TempDir::new().unwrap();
    let path = file(&dir, "notes.md");
    left_behind(&dir, &[(7, Some(&path), "kept", 0)]);
    std::fs::write(&path, [0xff, 0x00, 0xfe]).unwrap();

    let mut editor = launch(&dir, &[], &unasked());
    assert_eq!(unsaved(&editor), ["kept"]);
    assert_eq!(numbers(&editor).last(), Some(&7));
    new_tab(&mut editor, "new");
    editor.on_idle();

    assert_eq!(snapshot_file(&dir, 7).as_deref(), Some("kept"));
    assert_eq!(snapshot_files(&dir), 2);
}

#[test]
fn three_relaunches_keep_one_copy_for_each_unsaved_tab() {
    let dir = TempDir::new().unwrap();
    let path = file(&dir, "notes.md");
    let mut editor = launch(&dir, &[&path], &unasked());
    type_into(&mut editor, "UNSAVED ");
    new_tab(&mut editor, "a thought");
    editor.on_idle();

    for _ in 0..3 {
        drop(editor);
        editor = launch(&dir, &[&path], &unasked());
        idle(&mut editor);

        assert_eq!(unsaved(&editor), ["UNSAVED on disk\n", "a thought"]);
        assert_eq!(snapshot_files(&dir), 2);
        assert_eq!(stored(&dir).len(), 2);
    }
}

/// Two copies of `notes.md` from a file since changed: `older`, then `newest`.
fn two_stale_copies(dir: &TempDir, path: &std::path::Path) {
    left_behind(dir, &[]);
    let mut store = Store::in_directory(dir.path().join("recovery"));
    let stale = Some(mdedit_file::Stamp::from_parts(Some(1), 1));
    for (id, text) in [(1, "older"), (2, "newest")] {
        store.write(id, Some(path), stale, text).unwrap();
        let snapshot = dir.path().join("recovery").join(format!("{id}.snapshot"));
        let at = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1000 * id);
        let handle = std::fs::File::options().write(true).open(snapshot);
        handle.unwrap().set_modified(at).unwrap();
    }
}

#[test]
fn declining_the_newest_keeps_an_older_copy_nobody_has_seen() {
    let dir = TempDir::new().unwrap();
    let path = file(&dir, "notes.md");
    two_stale_copies(&dir, &path);

    let conflict = Conflicted::saying(mdedit_app::prompt::Conflict::Reload);
    let editor = launch(&dir, &[&path], &conflict);

    assert_eq!(conflict.asked(), 1);
    assert_eq!(unsaved(&editor), ["older"]);
    assert_eq!(snapshot_file(&dir, 1).as_deref(), Some("older"));
    assert_eq!(snapshot_file(&dir, 2), None);
    assert_eq!(editor.workspace().tabs().len(), 2);
    assert_eq!(editor.workspace().active_path(), Some(path.as_path()));
    assert_eq!(editor.document().to_string(), "on disk\n");
}

#[test]
fn the_file_tab_is_the_one_showing_after_several_copies_come_back() {
    let dir = TempDir::new().unwrap();
    let path = file(&dir, "notes.md");
    two_stale_copies(&dir, &path);

    let editor = launch(&dir, &[&path], &unasked());

    assert_eq!(editor.workspace().active_path(), Some(path.as_path()));
    assert_eq!(editor.document().to_string(), "newest");
}

#[test]
fn a_gone_files_newest_copy_is_the_one_showing() {
    let dir = TempDir::new().unwrap();
    two_stale_copies(&dir, &dir.path().join("gone.md"));

    let editor = launch(&dir, &[], &unasked());

    assert_eq!(editor.document().to_string(), "newest");
}

#[test]
fn a_declined_file_that_will_not_open_leaves_the_older_copy_showing() {
    let dir = TempDir::new().unwrap();
    let path = file(&dir, "notes.md");
    two_stale_copies(&dir, &path);
    std::fs::write(&path, [0xff, 0x00, 0xfe]).unwrap();

    let conflict = Conflicted::saying(mdedit_app::prompt::Conflict::Reload);
    let editor = launch(&dir, &[], &conflict);

    assert_eq!(editor.document().to_string(), "older");
}

#[test]
fn the_last_file_restored_is_still_the_one_showing() {
    let dir = TempDir::new().unwrap();
    let (a, b) = (file(&dir, "a.md"), file(&dir, "b.md"));
    left_behind(&dir, &[(1, Some(&a), "A", 0), (2, Some(&b), "B", 0)]);

    let editor = launch(&dir, &[&a, &b], &unasked());

    assert_eq!(editor.workspace().active_path(), Some(b.as_path()));
}

/// An untitled tab holding a copy from an earlier run.
fn a_restored_thought(dir: &TempDir) -> Editor<Grid> {
    let mut first = launch(dir, &[], &unasked());
    new_tab(&mut first, "a thought");
    first.on_idle();
    drop(first);
    launch(dir, &[], &unasked())
}

#[test]
fn save_as_of_a_restored_untitled_tab_leaves_no_copy_behind() {
    let dir = TempDir::new().unwrap();
    let target = dir.path().join("thought.md");
    let mut second = a_restored_thought(&dir);
    assert!(second.save_as(&target));
    assert_eq!(stored(&dir), [""; 0]);
    drop(second);

    let third = launch(&dir, &[&target], &unasked());
    assert_eq!(third.workspace().tabs().len(), 1);
    assert_eq!(unsaved(&third), [""; 0]);
}

#[test]
fn a_failed_save_as_keeps_the_copy() {
    let dir = TempDir::new().unwrap();
    let mut second = a_restored_thought(&dir);
    assert!(!second.save_as(&dir.path().join("no such folder").join("thought.md")));
    drop(second);

    assert_eq!(stored(&dir), ["a thought"]);
}

// ---- MDEDIT-265: text typed with no tab open ----

/// The editor as a first start makes it: no tab, the sample showing.
fn sample(dir: &TempDir) -> Editor<Grid> {
    let mut editor = Editor::new(SAMPLE, Grid::new());
    editor.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));
    let _ = editor.build_frame(1200.0, 700.0, 1.0);
    idle(&mut editor);
    editor
}

/// The first frame puts the caret after the heading's concealed marker, so typing lands there.
fn sample_with(typed: &str) -> String {
    SAMPLE.replacen("# ", &format!("# {typed}"), 1)
}

fn restarted(dir: &TempDir) -> Editor<Grid> {
    let mut editor = Editor::new(SAMPLE, Grid::new());
    editor.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));
    editor.restore_unsaved_work(true);
    editor
}

fn only_tab_is_untitled_holding(editor: &Editor<Grid>, text: &str) {
    let tabs = editor.workspace().tabs();
    assert_eq!(tabs.len(), 1);
    assert!(tabs[0].is_untitled());
    assert_eq!(editor.document().to_string(), text);
}

#[test]
fn typing_with_no_tab_comes_back_after_a_restart() {
    let dir = TempDir::new().unwrap();
    let mut editor = sample(&dir);

    editor.insert_text("typed ");
    let typed = sample_with("typed ");
    assert!(editor.wake_after_event().is_some());
    only_tab_is_untitled_holding(&editor, &typed);
    idle(&mut editor);
    drop(editor);

    only_tab_is_untitled_holding(&restarted(&dir), &typed);
}

#[test]
fn closing_before_the_idle_beat_keeps_it_and_marks_a_clean_exit() {
    let dir = TempDir::new().unwrap();
    let session = dir.path().join("session.json");
    let mut editor = sample(&dir);

    editor.insert_text("typed ");
    assert!(editor.may_close());
    assert!(
        !editor.workspace().tabs().is_empty(),
        "or `wind_down` writes no session"
    );
    editor.save_session_on_exit(&session);
    drop(editor);

    assert!(mdedit_session::last_run_ended_cleanly(&session));
    only_tab_is_untitled_holding(&restarted(&dir), &sample_with("typed "));
}

#[test]
fn a_paste_with_no_tab_is_stored() {
    let dir = TempDir::new().unwrap();
    let mut editor = sample(&dir);

    paste(&mut editor, "PASTED ");
    idle(&mut editor);

    let pasted = editor.document().to_string();
    assert!(pasted.contains("PASTED "));
    assert_eq!(stored(&dir), [pasted]);
}

#[test]
fn a_toolbar_format_with_no_tab_is_stored_and_can_be_undone_and_redone() {
    let dir = TempDir::new().unwrap();
    let mut editor = sample(&dir);

    click_button(&mut editor, Action::Bold);
    let bold = editor.document().to_string();
    assert_ne!(bold, SAMPLE);
    idle(&mut editor);
    assert_eq!(editor.workspace().tabs().len(), 1);
    assert_eq!(stored(&dir), [bold.as_str()]);

    assert!(editor.apply_command(Command::Undo));
    assert_eq!(editor.document().to_string(), SAMPLE);
    idle(&mut editor);
    assert_eq!(editor.workspace().tabs().len(), 1, "the tab stays");
    assert_eq!(stored(&dir), [SAMPLE]);

    assert!(editor.apply_command(Command::Redo));
    assert_eq!(editor.document().to_string(), bold);
}

#[test]
fn an_edit_after_closing_every_tab_is_stored() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = settled(&dir, "# Notes\n");
    assert!(editor.close_all());

    editor.insert_text("after");
    idle(&mut editor);

    only_tab_is_untitled_holding(&editor, "after");
    assert_eq!(stored(&dir), ["after"]);
}

#[test]
fn looking_around_the_sample_makes_no_tab() {
    let dir = TempDir::new().unwrap();
    let mut editor = sample(&dir);

    assert!(editor.press_right(false));
    idle(&mut editor);
    editor.select_all();
    idle(&mut editor);
    editor.click_at(100.0, 100.0);
    idle(&mut editor);
    assert_eq!(editor.workspace().tabs().len(), 0, "nothing was edited");

    // Undone before the event ends: the revision has moved, the text has not.
    editor.insert_text("x");
    assert!(editor.apply_command(Command::Undo));
    idle(&mut editor);
    assert!(editor.may_close());

    assert_eq!(editor.workspace().tabs().len(), 0);
    assert_eq!(stored(&dir), [""; 0]);
}

#[test]
fn the_move_into_a_tab_leaves_the_view_and_the_history_alone() {
    let dir = TempDir::new().unwrap();
    let mut editor = sample(&dir);
    editor.toggle_mode();
    let mode = editor.mode();
    editor
        .document_mut()
        .set_selection(Selection::caret(ByteOffset::new(SAMPLE.len())));
    editor.insert_text("end");
    let _ = editor.build_frame(1200.0, 200.0, 1.0);
    let (offset, selection) = (editor.scroll_offset(), editor.document().selection());
    assert!(offset > 0.0, "scrolled, or the claim is empty");

    idle(&mut editor);
    let _ = editor.build_frame(1200.0, 200.0, 1.0);

    assert_eq!(editor.workspace().tabs().len(), 1);
    assert_eq!(editor.scroll_offset(), offset);
    assert_eq!(editor.document().selection(), selection);
    assert_eq!(editor.mode(), mode);
    assert!(editor.apply_command(Command::Undo));
    assert_eq!(editor.document().to_string(), SAMPLE);
}

#[test]
fn discarding_the_tab_brings_the_sample_back_for_another_round() {
    let dir = TempDir::new().unwrap();
    let mut editor = sample(&dir);
    editor.with_prompt(Box::new(AlwaysDiscard));

    editor.insert_text("one ");
    idle(&mut editor);
    let first = editor.workspace().tabs()[0].display_name();
    assert!(editor.apply_command(Command::Close));
    assert_eq!(editor.workspace().tabs().len(), 0);
    assert_eq!(editor.document().to_string(), SAMPLE);
    idle(&mut editor);
    assert_eq!(editor.workspace().tabs().len(), 0);

    editor.insert_text("two ");
    idle(&mut editor);

    only_tab_is_untitled_holding(&editor, &sample_with("two "));
    assert_ne!(editor.workspace().tabs()[0].display_name(), first);
    assert_eq!(stored(&dir), [sample_with("two ")]);
}

#[test]
fn opening_a_file_over_the_untouched_sample_makes_only_its_tab() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("notes.md");
    std::fs::write(&path, "# Notes\n").unwrap();
    let mut editor = sample(&dir);

    assert!(editor.open_paths(std::slice::from_ref(&path)));
    idle(&mut editor);
    assert!(editor.may_close());

    assert_eq!(editor.workspace().tabs().len(), 1);
    assert!(editor.workspace().tabs()[0].path().is_some());
}

// ---- MDEDIT-265: a tab whose file cannot be read shows the scratch document ----

/// Its index into `mdedit_file::choices()`, as `encodings.rs` has it.
const WINDOWS_1252: usize = 4;
const UNDECODABLE: &[u8] = b"caf\xe9 \x81\x8d";

/// A sample editor that has just opened a file it cannot decode.
fn undecodable(dir: &TempDir) -> (Editor<Grid>, std::path::PathBuf) {
    let path = dir.path().join("legacy.txt");
    std::fs::write(&path, UNDECODABLE).unwrap();
    let mut editor = sample(dir);
    assert!(!editor.open_paths(std::slice::from_ref(&path)));
    let _ = editor.build_frame(1200.0, 700.0, 1.0);
    idle(&mut editor);
    (editor, path)
}

fn click_tab(editor: &mut Editor<Grid>, index: usize) {
    let _ = editor.build_frame(1200.0, 700.0, 1.0);
    let rect = editor.tab_rects()[index];
    editor.click(rect.x + 5.0, toolbar::HEIGHT + tabs::STRIP_HEIGHT / 2.0);
    assert_eq!(editor.workspace().active(), Some(index));
}

#[test]
fn typing_over_an_unreadable_file_goes_to_an_untitled_tab() {
    let dir = TempDir::new().unwrap();
    let session = dir.path().join("session.json");
    let (mut editor, path) = undecodable(&dir);
    assert_eq!(editor.workspace().tabs().len(), 1);

    editor.insert_text("typed ");
    let typed = editor.document().to_string();
    assert!(typed.contains("typed "));
    idle(&mut editor);

    assert_eq!(editor.workspace().tabs().len(), 2);
    assert_eq!(editor.workspace().active(), Some(1));
    assert!(editor.workspace().tabs()[1].is_untitled());
    assert!(editor.is_modified());
    assert_eq!(editor.document().to_string(), typed);
    assert_eq!(stored(&dir), [typed.as_str()]);
    assert!(editor.may_close());
    editor.save_session_on_exit(&session);

    click_tab(&mut editor, 0);
    assert_eq!(editor.workspace().tabs()[0].path(), Some(path.as_path()));
    assert!(editor.apply_command(Command::ReopenWith(WINDOWS_1252)));
    assert!(editor.document().to_string().starts_with("café "));
    assert_eq!(std::fs::read(&path).unwrap(), UNDECODABLE);
    drop(editor);

    let (workspace, _) = Workspace::restore_session(&session).unwrap();
    let mut next = Editor::with_workspace(workspace, Grid::new());
    next.activate_saved_tab();
    next.with_snapshot_store(Store::in_directory(dir.path().join("recovery")));
    next.restore_unsaved_work(true);

    assert_eq!(next.workspace().tabs().len(), 2);
    assert!(next.workspace().tabs()[1].is_untitled());
    assert_eq!(next.document().to_string(), typed);
}

#[test]
fn close_all_after_typing_over_an_unreadable_file_leaves_nothing() {
    let dir = TempDir::new().unwrap();
    let (mut editor, path) = undecodable(&dir);
    editor.with_prompt(Box::new(AlwaysDiscard));

    editor.insert_text("typed ");
    idle(&mut editor);
    assert!(editor.apply_command(Command::CloseAll));
    assert_eq!(editor.workspace().tabs().len(), 0);
    idle(&mut editor);

    assert_eq!(editor.workspace().tabs().len(), 0);
    assert_eq!(stored(&dir), [""; 0]);
    assert_eq!(std::fs::read(&path).unwrap(), UNDECODABLE);
}

#[test]
fn looking_at_an_unreadable_file_makes_no_extra_tab() {
    let dir = TempDir::new().unwrap();
    let (mut editor, _) = undecodable(&dir);

    assert!(editor.press_right(false));
    idle(&mut editor);
    editor.click_at(100.0, 100.0);
    idle(&mut editor);
    assert!(editor.may_close());

    assert_eq!(editor.workspace().tabs().len(), 1);
    assert_eq!(stored(&dir), [""; 0]);
}

#[test]
fn text_typed_before_an_unreadable_file_is_opened_stays_in_its_tab() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("legacy.txt");
    std::fs::write(&path, UNDECODABLE).unwrap();
    let mut editor = sample(&dir);
    editor.insert_text("first ");
    idle(&mut editor);

    assert!(!editor.open_paths(std::slice::from_ref(&path)));
    idle(&mut editor);
    assert_eq!(editor.workspace().tabs().len(), 2);
    assert_eq!(stored(&dir), [sample_with("first ")]);

    editor.insert_text("second ");
    idle(&mut editor);
    assert_eq!(editor.workspace().tabs().len(), 3);
    assert_eq!(
        unsaved(&editor),
        [sample_with("first "), editor.document().to_string()]
    );
    assert!(editor.document().to_string().contains("second "));
}

// ---- text whose file cannot be given back (MDEDIT-264) ----

const SHARE: &str = r"\\server\share\notes.md";

fn tab_names(editor: &Editor<Grid>) -> Vec<String> {
    let tabs = editor.workspace().tabs();
    tabs.iter().map(mdedit_session::Tab::display_name).collect()
}

fn manifest_text(dir: &TempDir) -> String {
    let path = dir.path().join("recovery").join("manifest.json");
    std::fs::read_to_string(path).unwrap_or_default()
}

/// The one tab an entry for a network file comes back as.
fn assert_recovered(editor: &Editor<Grid>, text: &str) {
    assert_eq!(tab_names(editor), ["notes.md (recovered)"]);
    let tab = &editor.workspace().tabs()[0];
    assert!(tab.is_modified());
    assert!(tab.is_untitled());
    assert_eq!(tab.path(), None);
    let document = &tab.open().unwrap().document;
    assert_eq!(document.to_string(), text);
    assert_eq!(document.language().name(), "Markdown");
}

#[test]
fn a_network_files_text_comes_back_named_and_unbound_across_restarts() {
    let dir = TempDir::new().unwrap();
    left_behind(
        &dir,
        &[(3, Some(std::path::Path::new(SHARE)), "# only copy\n", 0)],
    );

    let mut first = launch(&dir, &[], &unasked());
    assert_recovered(&first, "# only copy\n");
    let session = dir.path().join("session.json");
    first.workspace().save_session(&session).unwrap();
    let listed = std::fs::read_to_string(&session).unwrap();
    assert!(!listed.contains("notes.md"), "{listed}");
    idle(&mut first);
    assert!(!manifest_text(&dir).contains("server"));
    drop(first);

    for _ in 0..2 {
        let mut next = launch(&dir, &[], &unasked());
        assert_recovered(&next, "# only copy\n");
        idle(&mut next);
        assert_eq!(snapshot_files(&dir), 1);
        assert_eq!(stored(&dir), ["# only copy\n"]);
    }
}

/// A verbatim path to a file that is there, with a stamp that does not match it: were the path kept,
/// the file would be looked at and the conflict asked about.
#[cfg(windows)]
#[test]
fn a_device_path_is_not_looked_at() {
    let dir = TempDir::new().unwrap();
    let path = file(&dir, "notes.md");
    let verbatim = format!(r"\\?\{}", path.display()).replace('\\', "\\\\");
    let recovery = dir.path().join("recovery");
    std::fs::create_dir_all(&recovery).unwrap();
    std::fs::write(recovery.join("1.snapshot"), "edit").unwrap();
    manifest(
        &dir,
        &[format!(
            r#"{{"id":1,"path":"{verbatim}","modified_ms":1,"len":1}}"#
        )],
    );

    let conflict = unasked();
    let editor = launch(&dir, &[], &conflict);
    assert_eq!(conflict.asked(), 0);
    assert_recovered(&editor, "edit");
}

#[test]
fn save_as_of_a_recovered_tab_offers_the_name_and_leaves_no_copy() {
    let dir = TempDir::new().unwrap();
    left_behind(&dir, &[(3, Some(std::path::Path::new(SHARE)), "kept", 0)]);
    let target = dir.path().join("elsewhere.md");
    let mut editor = launch(&dir, &[], &unasked());
    idle(&mut editor);

    let offered = std::rc::Rc::new(std::cell::RefCell::new(None));
    let (seen, chosen) = (std::rc::Rc::clone(&offered), target.clone());
    editor.with_file_picker(Box::new(move |suggestion| {
        *seen.borrow_mut() = suggestion.map(str::to_owned);
        Some(chosen.clone())
    }));
    assert!(editor.save_as_prompted());

    assert_eq!(offered.borrow().as_deref(), Some("notes.md"));
    assert_eq!(editor.workspace().tabs()[0].path(), Some(target.as_path()));
    assert_eq!(tab_names(&editor), ["elsewhere.md"]);
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "kept");
    assert_eq!(snapshot_files(&dir), 0);
    assert_eq!(manifest_text(&dir), "");
}

#[test]
fn discarding_a_recovered_tab_leaves_no_copy() {
    let dir = TempDir::new().unwrap();
    left_behind(&dir, &[(3, Some(std::path::Path::new(SHARE)), "kept", 0)]);
    let mut editor = launch(&dir, &[], &unasked());
    idle(&mut editor);

    editor.with_prompt(Box::new(AlwaysDiscard));
    assert!(editor.apply_command(Command::Close));

    assert_eq!(snapshot_files(&dir), 0);
    assert_eq!(manifest_text(&dir), "");
}

#[test]
fn a_file_that_has_gone_comes_back_under_its_name() {
    let dir = TempDir::new().unwrap();
    let path = stored_edit(&dir, "# Notes\n");
    std::fs::remove_file(&path).unwrap();

    for _ in 0..3 {
        let mut editor = launch(&dir, &[], &unasked());
        assert_recovered(&editor, "# MY EDITNotes\n");
        idle(&mut editor);
        assert_eq!(snapshot_files(&dir), 1);
    }
}

#[test]
fn a_file_that_will_not_open_leaves_its_text_under_its_name() {
    let dir = TempDir::new().unwrap();
    let path = file(&dir, "notes.md");
    left_behind(&dir, &[(7, Some(&path), "kept", 0)]);
    std::fs::write(&path, [0xff, 0x00, 0xfe]).unwrap();

    let editor = launch(&dir, &[], &unasked());
    assert_eq!(
        tab_names(&editor).last().map(String::as_str),
        Some("notes.md (recovered)")
    );
}

#[test]
fn network_copies_of_one_name_come_back_as_separate_tabs() {
    let dir = TempDir::new().unwrap();
    let other = std::path::Path::new(r"\\other\share\notes.md");
    let share = std::path::Path::new(SHARE);
    left_behind(
        &dir,
        &[
            (1, Some(share), "older", 100),
            (2, Some(share), "newest", 0),
            (3, Some(other), "other", 0),
        ],
    );

    let mut editor = launch(&dir, &[], &unasked());
    idle(&mut editor);
    drop(editor);
    let editor = launch(&dir, &[], &unasked());

    assert_eq!(tab_names(&editor), ["notes.md (recovered)"; 3]);
    let mut texts = unsaved(&editor);
    texts.sort();
    assert_eq!(texts, ["newest", "older", "other"]);
}

/// A grid with no icon font draws each tab's badge, so the glyphs count which one: "MD", not "TXT".
#[test]
fn a_recovered_tab_wears_its_files_icon() {
    let dir = TempDir::new().unwrap();
    left_behind(&dir, &[(3, Some(std::path::Path::new(SHARE)), "kept", 0)]);
    let mut editor = launch(&dir, &[], &unasked());

    let quads = editor.build_frame(1200.0, 700.0, 1.0);
    let rect = editor.tab_rects()[0];
    let drawn = quads
        .iter()
        .filter(|quad| {
            quad.uv != [0.0, 0.0, 1.0, 1.0]
                && (rect.icon_x()..rect.label_x()).contains(&quad.rect[0])
                && (toolbar::HEIGHT..toolbar::HEIGHT + STRIP_HEIGHT).contains(&quad.rect[1])
        })
        .count();

    assert_eq!(drawn, Icon::Note.badge().len());
}
