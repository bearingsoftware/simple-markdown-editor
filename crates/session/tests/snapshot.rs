//! Unsaved work: what survives, what is refused, and what must not linger.
//!
//! The lifecycle claims matter more than the happy path. A stored copy that outlives the work it
//! holds offers to restore something already on disk, which teaches people to dismiss the offer — so
//! "deleted on save" and "deleted when its tab closes" are as much the feature as "written at all".
//!
//! Since MDEDIT-66 a copy is **not** cleared on a clean exit: surviving an ordinary quit is the
//! point.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mdedit_session::PathRejected;
use mdedit_session::snapshot::Store;
use tempfile::TempDir;

fn store(dir: &TempDir) -> Store {
    Store::in_directory(dir.path().join("recovery"))
}

/// A real file, because the manifest's paths go through the session boundary on the way back and
/// that boundary requires a path that exists.
fn a_file(dir: &TempDir, name: &str) -> std::path::PathBuf {
    let path = dir.path().join(name);
    std::fs::write(&path, "on disk\n").unwrap();
    path
}

#[test]
fn a_snapshot_survives_and_comes_back() {
    let dir = TempDir::new().unwrap();
    let path = a_file(&dir, "notes.md");

    let mut writer = store(&dir);
    writer
        .write(
            1,
            Some(&path),
            mdedit_file::Stamp::of(&path),
            "unsaved work\n",
        )
        .unwrap();

    // A separate store, as the next run's would be.
    let mut reader = store(&dir);
    let (recovered, skipped) = reader.read_all();

    assert!(skipped.is_empty(), "{skipped:?}");
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].text, "unsaved work\n");
    assert_eq!(recovered[0].path.as_deref(), Some(path.as_path()));
}

/// The case with the most to lose: a buffer that was never saved anywhere has no path to identify
/// it, which is why snapshots are addressed by their own id.
#[test]
fn an_untitled_buffer_comes_back_too() {
    let dir = TempDir::new().unwrap();
    let mut writer = store(&dir);
    writer.write(7, None, None, "never saved\n").unwrap();

    let (recovered, skipped) = store(&dir).read_all();
    assert!(skipped.is_empty(), "{skipped:?}");
    assert_eq!(recovered.len(), 1);
    assert!(recovered[0].path.is_none());
    assert_eq!(recovered[0].text, "never saved\n");
}

#[test]
fn writing_twice_replaces_rather_than_accumulates() {
    let dir = TempDir::new().unwrap();
    let mut writer = store(&dir);
    writer.write(1, None, None, "first\n").unwrap();
    writer.write(1, None, None, "second\n").unwrap();

    let (recovered, _) = store(&dir).read_all();
    assert_eq!(recovered.len(), 1, "one buffer, one snapshot");
    assert_eq!(recovered[0].text, "second\n");
}

/// Saved work no longer needs protecting, and a snapshot that lingers would offer to restore what
/// is already on disk.
#[test]
fn forgetting_removes_it() {
    let dir = TempDir::new().unwrap();
    let mut writer = store(&dir);
    writer.write(1, None, None, "a\n").unwrap();
    writer.write(2, None, None, "b\n").unwrap();
    writer.forget(1).unwrap();

    let (recovered, _) = store(&dir).read_all();
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].text, "b\n");
}

/// Forgetting the last entry takes the manifest with it, so an empty store leaves no file behind to
/// be read, refused or worried about.
///
/// **Replaces `a_clean_exit_leaves_nothing_to_recover`.** A clean exit used to clear the lot — that
/// was how the editor told a crash from a quit — and MDEDIT-66 removed both the clearing and the
/// `clear` method with it. Forgetting one at a time is the only way entries leave now.
#[test]
fn forgetting_everything_leaves_nothing_behind() {
    let dir = TempDir::new().unwrap();
    let mut writer = store(&dir);
    writer.write(1, None, None, "a\n").unwrap();
    writer.write(2, None, None, "b\n").unwrap();
    writer.forget(1).unwrap();
    writer.forget(2).unwrap();

    let (recovered, skipped) = store(&dir).read_all();
    assert!(recovered.is_empty());
    assert!(skipped.is_empty(), "and nothing to complain about");
}

/// The manifest is a file this process wrote into a directory something else may reach, which is the
/// session file's position exactly — so it gets the session file's boundary.
#[test]
fn a_hostile_path_in_the_manifest_is_refused() {
    let dir = TempDir::new().unwrap();
    let recovery = dir.path().join("recovery");
    std::fs::create_dir_all(&recovery).unwrap();
    std::fs::write(recovery.join("1.snapshot"), "content\n").unwrap();
    std::fs::write(
        recovery.join("manifest.json"),
        r#"{"entries":[{"id":1,"path":"\\\\evil.example\\share\\x.md"}]}"#,
    )
    .unwrap();

    let (recovered, skipped) = store(&dir).read_all();
    assert!(recovered.is_empty(), "a UNC path must not be opened");
    assert_eq!(skipped.len(), 1);
    assert!(skipped[0].contains("refused"), "{skipped:?}");

    // And the boundary itself is unchanged — this test would be worthless if `validate` had been
    // loosened to make the feature work.
    assert!(matches!(
        mdedit_session::path::validate(std::path::Path::new(r"\\evil.example\share\x.md")),
        Err(PathRejected::NetworkOrDevice(_))
    ));
}

/// A recovery file must never be a reason the editor will not start.
#[test]
fn a_malformed_manifest_is_reported_not_fatal() {
    let dir = TempDir::new().unwrap();
    let recovery = dir.path().join("recovery");
    std::fs::create_dir_all(&recovery).unwrap();
    std::fs::write(recovery.join("manifest.json"), "{not json at all").unwrap();

    let (recovered, skipped) = store(&dir).read_all();
    assert!(recovered.is_empty());
    assert_eq!(skipped.len(), 1);
    assert!(skipped[0].contains("malformed"), "{skipped:?}");
}

/// A manifest naming a snapshot whose file has gone — deleted by hand, or a half-finished clear.
#[test]
fn a_missing_snapshot_file_is_skipped() {
    let dir = TempDir::new().unwrap();
    let recovery = dir.path().join("recovery");
    std::fs::create_dir_all(&recovery).unwrap();
    std::fs::write(recovery.join("manifest.json"), r#"{"entries":[{"id":9}]}"#).unwrap();

    let (recovered, skipped) = store(&dir).read_all();
    assert!(recovered.is_empty());
    assert_eq!(skipped.len(), 1);
    assert!(skipped[0].contains("missing"), "{skipped:?}");
}

#[test]
fn nothing_at_all_is_the_ordinary_case() {
    let dir = TempDir::new().unwrap();
    let (recovered, skipped) = store(&dir).read_all();
    assert!(recovered.is_empty());
    assert!(skipped.is_empty(), "a first run must not complain");
}

/// Written temp-then-rename, so an interrupted write leaves the previous snapshot intact rather
/// than a half-written one. Checked by proving no stray temporary is left behind.
#[test]
fn writing_leaves_no_temporary_behind() {
    let dir = TempDir::new().unwrap();
    let mut writer = store(&dir);
    writer.write(1, None, None, "content\n").unwrap();

    let strays: Vec<_> = std::fs::read_dir(dir.path().join("recovery"))
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "tmp"))
        .collect();
    assert!(strays.is_empty(), "{strays:?}");
}

/// The store must survive a directory it cannot write to, because the alternative is an editor that
/// will not run when its state directory is read-only.
#[test]
fn an_unwritable_directory_is_an_error_not_a_panic() {
    let mut writer = Store::in_directory(std::path::PathBuf::from("\0invalid"));
    assert!(writer.write(1, None, None, "x").is_err());
}

/// A missing file is not a hostile one.
///
/// `validate`'s last rule is that the path names an existing regular file. A stored edit whose file
/// has been *deleted* fails it — and dropping the entry took the text with it, in exactly the case
/// where the stored copy is the only copy left. It now comes back with no path instead.
#[test]
fn a_deleted_file_keeps_its_text_and_loses_its_path() {
    let dir = TempDir::new().unwrap();
    let path = a_file(&dir, "notes.md");

    let mut writer = store(&dir);
    writer
        .write(
            1,
            Some(&path),
            mdedit_file::Stamp::of(&path),
            "the only copy\n",
        )
        .unwrap();
    std::fs::remove_file(&path).unwrap();

    let (recovered, skipped) = store(&dir).read_all();
    assert_eq!(recovered.len(), 1, "the text must survive");
    assert_eq!(recovered[0].text, "the only copy\n");
    assert!(
        recovered[0].path.is_none(),
        "and come back with no file, since there is none"
    );
    assert_eq!(skipped.len(), 1, "said out loud rather than silently");
}

/// And relaxing that one rule relaxed nothing else. These are the security rules, and they still
/// refuse outright rather than downgrading — a UNC path is not a file that happens to be missing.
#[test]
fn the_security_rules_still_refuse_outright() {
    let dir = TempDir::new().unwrap();
    let recovery = dir.path().join("recovery");
    std::fs::create_dir_all(&recovery).unwrap();
    std::fs::write(recovery.join("1.snapshot"), "content\n").unwrap();
    std::fs::write(recovery.join("2.snapshot"), "content\n").unwrap();
    std::fs::write(
        recovery.join("manifest.json"),
        r#"{"entries":[
            {"id":1,"path":"\\\\evil.example\\share\\x.md"},
            {"id":2,"path":"relative/note.md"}
        ]}"#,
    )
    .unwrap();

    let (recovered, skipped) = store(&dir).read_all();
    assert!(
        recovered.is_empty(),
        "neither may come back, with or without its path: {recovered:?}"
    );
    assert_eq!(skipped.len(), 2);
    assert!(skipped.iter().all(|s| s.contains("refused")), "{skipped:?}");
}

/// The stamp is stored alongside the text, and comes back exactly — a stamp that shifted on the way
/// through JSON would report every restored file as modified.
#[test]
fn the_stamp_round_trips_exactly() {
    let dir = TempDir::new().unwrap();
    let path = a_file(&dir, "notes.md");
    let taken = mdedit_file::Stamp::of(&path).unwrap();

    let mut writer = store(&dir);
    writer
        .write(1, Some(&path), mdedit_file::Stamp::of(&path), "unsaved\n")
        .unwrap();

    let (recovered, _) = store(&dir).read_all();
    assert_eq!(recovered[0].stamp, Some(taken));
}

/// A buffer with no file has no stamp to store.
#[test]
fn a_scratch_buffer_has_no_stamp() {
    let dir = TempDir::new().unwrap();
    let mut writer = store(&dir);
    writer.write(1, None, None, "a thought\n").unwrap();

    let (recovered, _) = store(&dir).read_all();
    assert!(recovered[0].stamp.is_none());
}

// ---- the size caps are bounds on hostile input (MDEDIT-218) ----

const MANIFEST_CAP: usize = 1024 * 1024;

fn manifest_padded_to(store_dir: &std::path::Path, size: usize) {
    std::fs::create_dir_all(store_dir).unwrap();
    let body = r#"{"entries":[]}"#;
    std::fs::write(
        store_dir.join("manifest.json"),
        format!("{body}{}", " ".repeat(size - body.len())),
    )
    .unwrap();
}

#[test]
fn a_manifest_at_the_cap_is_read() {
    let dir = TempDir::new().unwrap();
    manifest_padded_to(&dir.path().join("recovery"), MANIFEST_CAP);
    let (recovered, skipped) = store(&dir).read_all();
    assert!(recovered.is_empty());
    assert!(skipped.is_empty(), "{skipped:?}");
}

#[test]
fn a_manifest_over_the_cap_is_refused_and_named() {
    for size in [MANIFEST_CAP + 1, 3 * MANIFEST_CAP] {
        let dir = TempDir::new().unwrap();
        manifest_padded_to(&dir.path().join("recovery"), size);
        let (recovered, skipped) = store(&dir).read_all();
        assert!(recovered.is_empty());
        assert_eq!(skipped.len(), 1, "{size}: {skipped:?}");
        assert!(skipped[0].contains("byte limit"), "{}", skipped[0]);
    }
}

/// Unsaved work is the one thing here that can be large: a snapshot well past a megabyte comes back
/// whole, so the cap is a bound and not a trap for an ordinary big document.
#[test]
fn a_snapshot_of_a_couple_of_megabytes_comes_back_whole() {
    let dir = TempDir::new().unwrap();
    let text = "a".repeat(2 * 1024 * 1024);

    let mut writer = store(&dir);
    writer.write(1, None, None, &text).unwrap();

    let (recovered, skipped) = store(&dir).read_all();
    assert!(skipped.is_empty(), "{skipped:?}");
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].text.len(), text.len());
}

/// The store opened without a path sits in `recovery`, beside the session file. Only observed: the
/// real directory is the user's.
#[test]
fn the_default_store_sits_beside_the_session_file() {
    let expected = mdedit_session::default_session_path()
        .and_then(|session| session.parent().map(|dir| dir.join("recovery")));

    let described = Store::beside_session().map(|store| format!("{store:?}"));

    match (expected, described) {
        (Some(directory), Some(described)) => assert!(
            described.contains(&format!("directory: {directory:?}")),
            "{described} does not name {directory:?}"
        ),
        (None, None) => {}
        (expected, described) => panic!("{expected:?} but {described:?}"),
    }
}

// ---- numbers already in use (MDEDIT-252) ----

#[test]
fn a_number_is_used_whether_the_manifest_or_only_a_file_holds_it() {
    let dir = TempDir::new().unwrap();
    let recovery = dir.path().join("recovery");
    std::fs::create_dir_all(&recovery).unwrap();
    std::fs::write(
        recovery.join("manifest.json"),
        r#"{"entries":[{"id":3},{"id":9,"path":"relative.md"}]}"#,
    )
    .unwrap();
    std::fs::write(recovery.join("5.snapshot"), "orphan").unwrap();
    std::fs::write(recovery.join("7.tmp"), "half written").unwrap();

    let mut reader = store(&dir);
    assert_eq!(Vec::from_iter(reader.used_ids()), [5]);
    let _ = reader.read_all();

    // Entry 3 had no file, so reading dropped it. A refused one is kept.
    assert_eq!(Vec::from_iter(reader.used_ids()), [5, 9]);
    std::fs::write(recovery.join("3.snapshot"), "kept").unwrap();
    let _ = reader.read_all();
    assert_eq!(Vec::from_iter(reader.used_ids()), [3, 5, 9]);
}

#[test]
fn two_entries_under_one_number_give_one_text_back() {
    let dir = TempDir::new().unwrap();
    let recovery = dir.path().join("recovery");
    std::fs::create_dir_all(&recovery).unwrap();
    std::fs::write(recovery.join("2.snapshot"), "once").unwrap();
    std::fs::write(
        recovery.join("manifest.json"),
        r#"{"entries":[{"id":2},{"id":2}]}"#,
    )
    .unwrap();

    let (recovered, _) = store(&dir).read_all();
    assert_eq!(recovered.len(), 1);
}
