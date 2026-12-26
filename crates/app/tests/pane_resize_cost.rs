//! What one step of dragging the file pane's edge costs. A measurement, not an assertion.
//!
//! ```text
//! cargo test --release -p mdedit-app --test app -- pane_resize_cost:: --ignored --nocapture
//! ```
//!
//! Every step changes the wrapping width, which is in the layout cache's key, so each frame lays the
//! viewport out again (MDEDIT-232).

// Printing *is* the output of this file.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout
)]

use std::time::Instant;

use mdedit_app::editor::Editor;
use mdedit_app::view::Chrome;
use mdedit_session::Workspace;
use tempfile::TempDir;

use crate::stub;
use stub::{Grid, MARGIN};

const WIDTH: f32 = 1200.0;
const HEIGHT: f32 = MARGIN + 800.0;

#[test]
#[ignore = "a measurement, not an assertion"]
fn a_drag_step_on_a_long_document() {
    let mut text = String::new();
    for index in 0..2_000 {
        text.push_str(
            "A paragraph of ordinary prose that runs on for long enough to wrap several times in \
             an eight-hundred pixel viewport, so that a narrower one wraps it differently.\n\n",
        );
        if index % 20 == 0 {
            text.push_str("## A heading\n\n");
        }
    }
    println!("document: {} bytes", text.len());

    let dir = TempDir::new().unwrap();
    let path = dir.path().join("long.md");
    std::fs::write(&path, &text).unwrap();
    let mut workspace = Workspace::new();
    workspace.add(path);
    let mut editor = Editor::with_workspace(workspace, Grid::new());
    editor.activate_saved_tab();
    editor.toggle_chrome();
    assert_eq!(editor.chrome(), Chrome::Pane);
    for _ in 0..3 {
        let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    }

    editor.click(200.0, 300.0);
    let mut samples = Vec::new();
    // Each width is new, so no step is served from the cache.
    for step in 1..=280_u16 {
        let x = 200.0 + f32::from(step);
        let started = Instant::now();
        let _ = editor.move_pointer(x, 300.0);
        editor.on_pointer_moved((x, 300.0));
        let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
        samples.push(started.elapsed());
    }
    editor.release_left();
    assert_eq!(editor.row_rects()[0].width, 480.0);

    samples.sort_unstable();
    println!(
        "drag step: p50 {:?}  p90 {:?}  p99 {:?}",
        samples[samples.len() / 2],
        samples[samples.len() * 90 / 100],
        samples[samples.len() * 99 / 100],
    );
}
