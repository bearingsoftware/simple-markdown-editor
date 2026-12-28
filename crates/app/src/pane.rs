//! The file pane: where each open file's row sits, and what a click on one means.
//!
//! Geometry only — no GPU types, no text engine, no window, exactly as [`crate::tabs`] is. Everything
//! here is in **device-independent pixels**; the renderer multiplies by the scale factor once.
//!
//! # The first chrome with internal state
//!
//! The tab strip needed no scrolling and no hit-testing beyond "which x", because it is one row that
//! always fits — a tab that does not fit is simply not laid out. A pane cannot do that: a workspace
//! with forty files open has to reach the fortieth, so the pane scrolls, and scrolling means a click
//! at a given y refers to a different row depending on state the pane owns.
//!
//! That is the whole of the difficulty in this feature, and it is why the offset is a parameter to
//! both [`layout`] and [`hit_test`] rather than something either of them remembers. The two cannot
//! disagree about where a row is if neither of them knows.

use std::path::Path;

/// Width of the pane until its edge is dragged, and after a double-click on it (MDEDIT-232).
///
/// A width in pixels, not a share of the window. In a window narrower than twice the chosen width
/// the half-window limit of [`drawn_width`] applies, so there the wrapping width, which keys every
/// cached layout, does depend on the window's width in two ways.
pub const DEFAULT_WIDTH: f32 = 200.0;

/// Narrowest the edge can be dragged to.
pub const MIN_WIDTH: f32 = 140.0;

/// Widest the edge can be dragged to.
pub const MAX_WIDTH: f32 = 480.0;

/// How far inside the edge a press still takes hold of it. Small, so the close cross keeps its own.
pub const EDGE_INSIDE: f32 = 2.0;

/// And how far outside, over the document's margin.
pub const EDGE_OUTSIDE: f32 = 3.0;

/// The width to draw: the chosen one, but never more than half the window.
///
/// The cap wins over [`MIN_WIDTH`] in a tiny window, so this is a `min` and not a `clamp`, which
/// panics when its bounds cross.
#[must_use]
pub fn drawn_width(chosen: f32, window: f32) -> f32 {
    chosen.min(window / 2.0).max(0.0)
}

/// Whether a point is on the pane's right edge, where a press resizes it.
///
/// `y` is relative to the pane's top; `width` and `height` are the pane's own.
#[must_use]
pub fn on_edge(x: f32, y: f32, width: f32, height: f32) -> bool {
    (width - EDGE_INSIDE..width + EDGE_OUTSIDE).contains(&x) && (0.0..height).contains(&y)
}

/// Height of one row.
pub const ROW_HEIGHT: f32 = 28.0;

/// Height of the header above the list (MDEDIT-229).
///
/// Fixed at the top and never scrolled: the rows start below it, so [`layout`], [`reveal`] and
/// [`hit_test`] all measure from `HEADER_HEIGHT` and a click in it is no row's.
pub const HEADER_HEIGHT: f32 = 28.0;

/// Width of the accent bar on the active row's left edge.
pub const ACCENT_WIDTH: f32 = 3.0;

/// How far the active and hovered rows' fill stands in from the pane's sides (MDEDIT-231).
pub const PILL_INSET_X: f32 = 4.0;

/// And from the top and bottom of its row.
pub const PILL_INSET_Y: f32 = 2.0;

/// The corner radius of that fill.
pub const PILL_RADIUS: f32 = 4.0;

/// Padding at the left of a row's label.
const LABEL_PADDING: f32 = 14.0;

/// Width of the close region at the right of each row.
const CLOSE_WIDTH: f32 = 24.0;

/// The column a row's type icon sits in, its gap included (MDEDIT-174).
///
/// It comes off the name's width, which is the whole of its cost: the pane is narrow, so an
/// icon is eighteen pixels a name no longer has. That is what makes MDEDIT-121's truncation the thing
/// to keep honest — the name must be measured against what is left, not against what used to be there.
pub const ICON_WIDTH: f32 = 18.0;

/// Between a row's name and its folder (MDEDIT-230).
///
/// Fixed rather than a measured space, which a text engine need not give a glyph.
pub const FOLDER_GAP: f32 = 6.0;

/// The fewest characters of a folder worth drawing, unless the whole name is shorter (MDEDIT-230).
pub const FOLDER_MIN_GLYPHS: usize = 3;

/// What tells apart two rows with one file name: the folder the file is in (MDEDIT-230).
///
/// The last component of the parent only. A file at a drive's root, or a path with no directory in
/// it, has none.
#[must_use]
pub fn folder_hint(path: &Path) -> Option<String> {
    Some(path.parent()?.file_name()?.to_string_lossy().into_owned())
}

/// How a label is drawn in the room it has (MDEDIT-238).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cut {
    /// Every glyph fits.
    Whole,
    /// The first `glyphs` fit with the ellipsis after them.
    Ellipsed {
        /// How many glyphs are drawn before the ellipsis.
        glyphs: usize,
        /// Where the ellipsis starts, from the label's origin.
        ellipsis_at: f32,
    },
    /// Not enough for the ellipsis, or fewer than `fewest` glyphs would be drawn before it.
    Nothing,
}

/// How a label of `glyphs`, each `(x, advance)` in order, is drawn in `room`. `ellipsis` gives the
/// ellipsis's width, asked for only when something is cut.
///
/// The ellipsis is only drawn when something is cut, and it goes after the last glyph kept, so the
/// whole drawn label ends inside `room`. `fewest` is the least that may be kept before it: a folder
/// needs a few characters to say anything, where a name is cut to whatever there is.
#[must_use]
pub fn cut(glyphs: &[(f32, f32)], room: f32, ellipsis: impl FnOnce() -> f32, fewest: usize) -> Cut {
    if glyphs.iter().all(|(x, advance)| x + advance <= room) {
        return Cut::Whole;
    }
    let ellipsis = ellipsis();
    if ellipsis > room {
        return Cut::Nothing;
    }
    let kept = room - ellipsis;
    let glyphs_kept = glyphs
        .iter()
        .take_while(|(x, advance)| x + advance <= kept)
        .count();
    if glyphs_kept < fewest {
        return Cut::Nothing;
    }
    // The furthest edge kept, not the last glyph's: a right-to-left run runs its x backwards.
    let ellipsis_at = glyphs[..glyphs_kept]
        .iter()
        .map(|(x, advance)| x + advance)
        .fold(0.0, f32::max);
    Cut::Ellipsed {
        glyphs: glyphs_kept,
        ellipsis_at,
    }
}

/// What the right-hand slot of a row shows (MDEDIT-229).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    /// The close cross.
    Close,
    /// The dot of unsaved changes.
    Modified,
}

/// Which mark a row wears, if any.
///
/// The dot is always shown, because unsaved work must never hide. The cross is shown on the row the
/// pointer is on and on the active one, so every other row is just a name — and the click region
/// stays on every row regardless, since the only row whose cross is hidden is one the pointer is not
/// on.
#[must_use]
pub fn marker(modified: bool, hovered: bool, active: bool) -> Option<Marker> {
    if modified {
        Some(Marker::Modified)
    } else if hovered || active {
        Some(Marker::Close)
    } else {
        None
    }
}

/// Whether `y`, relative to the pane's top, is in the header.
#[must_use]
pub fn in_header(y: f32) -> bool {
    (0.0..HEADER_HEIGHT).contains(&y)
}

/// Where one row sits in the pane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowRect {
    /// Which tab this is.
    pub index: usize,
    /// Top edge, relative to the top of the pane, header included, and already scrolled.
    pub y: f32,
    /// The pane's width when the row was laid out.
    pub width: f32,
}

impl RowRect {
    /// Bottom edge.
    #[must_use]
    pub fn bottom(&self) -> f32 {
        self.y + ROW_HEIGHT
    }

    /// Where the type icon is drawn (MDEDIT-174).
    #[must_use]
    pub fn icon_x(&self) -> f32 {
        LABEL_PADDING
    }

    /// Where the label may be drawn: past the icon's column.
    #[must_use]
    pub fn label_x(&self) -> f32 {
        LABEL_PADDING + ICON_WIDTH
    }

    /// Width available to the label, before the close region.
    #[must_use]
    pub fn label_width(&self) -> f32 {
        (self.width - LABEL_PADDING - ICON_WIDTH - CLOSE_WIDTH).max(0.0)
    }

    /// The close region, as `(x, width)`.
    #[must_use]
    pub fn close_region(&self) -> (f32, f32) {
        (self.width - CLOSE_WIDTH, CLOSE_WIDTH)
    }

    /// Whether `x` falls on the close region rather than the body.
    #[must_use]
    pub fn is_close(&self, x: f32) -> bool {
        let (close_x, close_width) = self.close_region();
        x >= close_x && x < close_x + close_width
    }

    /// Whether `y` falls inside this row.
    #[must_use]
    pub fn contains(&self, y: f32) -> bool {
        y >= self.y && y < self.bottom()
    }
}

/// How tall the whole list is, scrolled or not. The header is not part of it.
#[must_use]
pub fn content_height(count: usize) -> f32 {
    #[allow(
        clippy::cast_precision_loss,
        reason = "a workspace with more tabs than an f32 can count is not reachable"
    )]
    let count = count as f32;
    count * ROW_HEIGHT
}

/// The furthest the pane may be scrolled, which is nothing when everything fits.
#[must_use]
pub fn max_scroll(count: usize, visible_height: f32) -> f32 {
    (content_height(count) - visible_height).max(0.0)
}

/// The smallest change to `scroll` that puts row `index` wholly inside the visible height, which is
/// the list's own: the pane's height less [`HEADER_HEIGHT`].
///
/// Callers clamp the result; this does not.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    reason = "a workspace with more tabs than an f32 can count is not reachable"
)]
pub fn reveal(scroll: f32, index: usize, visible_height: f32) -> f32 {
    let top = index as f32 * ROW_HEIGHT;
    let bottom = top + ROW_HEIGHT;
    if visible_height < ROW_HEIGHT || top < scroll {
        top
    } else if bottom > scroll + visible_height {
        bottom - visible_height
    } else {
        scroll
    }
}

/// Lays out the rows that are visible at `scroll`.
///
/// Only the visible ones, for the reason the strip stops at the edge: laying out forty labels to
/// draw eight is the mistake the renderer already avoids with document blocks.
///
/// `visible_height` is the list's own, below the header; each `y` is from the pane's top, so the
/// first row of an unscrolled list sits at [`HEADER_HEIGHT`].
///
/// `scroll` is how far down the list has been moved, and is clamped by the caller — a stale offset
/// produces an empty list rather than a panic.
#[must_use]
pub fn layout(count: usize, visible_height: f32, scroll: f32, width: f32) -> Vec<RowRect> {
    let mut rects = Vec::new();
    if visible_height <= 0.0 {
        return rects;
    }

    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a scroll offset is clamped to a non-negative height that fits an f32"
    )]
    let first = (scroll / ROW_HEIGHT).floor().max(0.0) as usize;

    for index in first..count {
        #[allow(
            clippy::cast_precision_loss,
            reason = "a workspace with more tabs than an f32 can count is not reachable"
        )]
        let top = index as f32 * ROW_HEIGHT - scroll;
        if top >= visible_height {
            break;
        }
        rects.push(RowRect {
            index,
            y: HEADER_HEIGHT + top,
            width,
        });
    }

    rects
}

/// What a click in the pane means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// Show this file.
    Select(usize),
    /// Close this file.
    Close(usize),
}

/// Resolves a click in the pane.
///
/// `x` and `y` are relative to the pane's top-left. The close region is checked before the body,
/// because it sits inside the row and the body would otherwise swallow it — as in the strip.
#[must_use]
pub fn hit_test(rects: &[RowRect], x: f32, y: f32) -> Option<Hit> {
    if y < HEADER_HEIGHT {
        return None;
    }
    let rect = rects.iter().find(|rect| rect.contains(y))?;
    if !(0.0..rect.width).contains(&x) {
        return None;
    }
    if rect.is_close(x) {
        Some(Hit::Close(rect.index))
    } else {
        Some(Hit::Select(rect.index))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        Cut, DEFAULT_WIDTH, HEADER_HEIGHT, Marker, ROW_HEIGHT, cut, folder_hint, in_header, layout,
        marker, max_scroll, reveal,
    };

    #[test]
    fn the_hint_is_the_parent_folders_own_name() {
        assert_eq!(
            folder_hint(Path::new("/proj/docs/README.md")).as_deref(),
            Some("docs")
        );
        assert_eq!(
            folder_hint(Path::new("docs/README.md")).as_deref(),
            Some("docs")
        );
    }

    #[test]
    fn a_file_with_no_named_parent_has_no_hint() {
        assert_eq!(folder_hint(Path::new("/a.md")), None);
        assert_eq!(folder_hint(Path::new("a.md")), None);
        assert_eq!(folder_hint(Path::new("../a.md")), None);
    }

    #[cfg(windows)]
    #[test]
    fn a_windows_path_is_read_and_a_drive_root_has_no_hint() {
        assert_eq!(
            folder_hint(Path::new(r"C:\proj\docs\README.md")).as_deref(),
            Some("docs")
        );
        assert_eq!(folder_hint(Path::new(r"C:\a.md")), None);
    }

    #[cfg(windows)]
    #[test]
    fn a_folder_that_is_not_unicode_is_read_lossily() {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;

        let folder = OsString::from_wide(&[u16::from(b'a'), 0xD800]);
        assert_eq!(
            folder_hint(&Path::new(&folder).join("x.md")).as_deref(),
            Some("a\u{FFFD}")
        );
    }

    #[test]
    fn a_label_that_fits_exactly_is_whole() {
        let five = [0.0, 8.0, 16.0, 24.0, 32.0].map(|x| (x, 8.0));
        assert_eq!(cut(&five, 40.0, || 8.0, 0), Cut::Whole);
        assert_eq!(cut(&[], 0.0, || 8.0, 3), Cut::Whole);
    }

    #[test]
    fn one_glyph_too_many_is_cut_before_the_ellipsis() {
        let five = [0.0, 8.0, 16.0, 24.0, 32.0].map(|x| (x, 8.0));
        assert_eq!(
            cut(&five, 39.0, || 8.0, 0),
            Cut::Ellipsed {
                glyphs: 3,
                ellipsis_at: 24.0
            }
        );
    }

    #[test]
    fn the_ellipsis_takes_its_own_width_from_the_room() {
        let five = [0.0, 8.0, 16.0, 24.0, 32.0].map(|x| (x, 8.0));
        assert_eq!(
            cut(&five, 32.0, || 8.0, 0),
            Cut::Ellipsed {
                glyphs: 3,
                ellipsis_at: 24.0
            }
        );
    }

    #[test]
    fn the_ellipsis_follows_the_furthest_glyph_kept_not_the_last() {
        // A right-to-left run first, its x falling; then left-to-right glyphs, cut inside them.
        let mixed = [
            (40.0, 8.0),
            (32.0, 8.0),
            (24.0, 8.0),
            (0.0, 8.0),
            (8.0, 8.0),
            (16.0, 8.0),
            (56.0, 8.0),
        ];
        assert_eq!(
            cut(&mixed, 60.0, || 8.0, 0),
            Cut::Ellipsed {
                glyphs: 6,
                ellipsis_at: 48.0
            }
        );
    }

    #[test]
    fn with_no_glyph_kept_the_ellipsis_is_at_the_start() {
        let five = [0.0, 8.0, 16.0, 24.0, 32.0].map(|x| (x, 8.0));
        assert_eq!(
            cut(&five, 8.0, || 8.0, 0),
            Cut::Ellipsed {
                glyphs: 0,
                ellipsis_at: 0.0
            }
        );
    }

    #[test]
    fn a_room_narrower_than_the_ellipsis_draws_nothing() {
        let five = [0.0, 8.0, 16.0, 24.0, 32.0].map(|x| (x, 8.0));
        assert_eq!(cut(&five, 7.0, || 8.0, 0), Cut::Nothing);
        assert_eq!(cut(&five, -50.0, || 8.0, 0), Cut::Nothing);
    }

    #[test]
    fn fewer_than_the_fewest_kept_draws_nothing() {
        let three = [0.0, 8.0, 16.0].map(|x| (x, 8.0));
        assert_eq!(cut(&three, 20.0, || 8.0, 3), Cut::Nothing);
        assert_eq!(
            cut(&three, 20.0, || 8.0, 0),
            Cut::Ellipsed {
                glyphs: 1,
                ellipsis_at: 8.0
            }
        );
    }

    #[test]
    fn the_first_row_starts_below_the_header() {
        assert_eq!(
            layout(3, ROW_HEIGHT * 3.0, 0.0, DEFAULT_WIDTH)[0].y,
            HEADER_HEIGHT
        );
    }

    #[test]
    fn a_row_scrolled_under_the_header_is_not_hit() {
        let rows = layout(10, ROW_HEIGHT * 3.0, ROW_HEIGHT / 2.0, DEFAULT_WIDTH);
        assert!(rows[0].y < HEADER_HEIGHT);
        assert_eq!(super::hit_test(&rows, 20.0, HEADER_HEIGHT - 1.0), None);
    }

    #[test]
    #[allow(clippy::expect_used)]
    fn the_last_row_is_whole_at_max_scroll() {
        let visible = ROW_HEIGHT * 3.5;
        let rows = layout(10, visible, max_scroll(10, visible), DEFAULT_WIDTH);
        let last = rows.last().expect("rows");
        assert_eq!(last.index, 9);
        assert_eq!(last.bottom(), HEADER_HEIGHT + visible);
    }

    #[test]
    fn the_first_pixel_below_the_header_is_the_first_row() {
        let rows = layout(3, ROW_HEIGHT * 3.0, 0.0, DEFAULT_WIDTH);
        assert_eq!(
            super::hit_test(&rows, 20.0, HEADER_HEIGHT),
            Some(super::Hit::Select(0))
        );
    }

    #[test]
    fn the_header_is_the_top_band() {
        assert!(in_header(0.0));
        assert!(in_header(HEADER_HEIGHT - 0.5));
        assert!(!in_header(HEADER_HEIGHT));
        assert!(!in_header(-1.0));
    }

    #[test]
    fn a_dot_is_always_shown_and_a_cross_only_where_wanted() {
        assert_eq!(marker(true, false, false), Some(Marker::Modified));
        assert_eq!(marker(true, true, true), Some(Marker::Modified));
        assert_eq!(marker(false, true, false), Some(Marker::Close));
        assert_eq!(marker(false, false, true), Some(Marker::Close));
        assert_eq!(marker(false, false, false), None);
    }

    #[test]
    fn a_visible_row_does_not_move_the_list() {
        assert_eq!(reveal(0.0, 2, ROW_HEIGHT * 5.0), 0.0);
        assert_eq!(reveal(ROW_HEIGHT, 3, ROW_HEIGHT * 5.0), ROW_HEIGHT);
    }

    #[test]
    fn a_row_above_the_top_scrolls_to_its_top() {
        assert_eq!(
            reveal(ROW_HEIGHT * 10.0, 4, ROW_HEIGHT * 5.0),
            ROW_HEIGHT * 4.0
        );
    }

    #[test]
    fn a_row_below_the_bottom_scrolls_just_far_enough() {
        assert_eq!(reveal(0.0, 7, ROW_HEIGHT * 5.0), ROW_HEIGHT * 3.0);
    }

    #[test]
    fn a_row_exactly_at_the_bottom_edge_is_already_visible() {
        assert_eq!(reveal(0.0, 4, ROW_HEIGHT * 5.0), 0.0);
        assert_eq!(reveal(0.0, 5, ROW_HEIGHT * 5.0), ROW_HEIGHT);
    }

    #[test]
    fn a_viewport_shorter_than_a_row_shows_its_top() {
        assert_eq!(reveal(0.0, 6, ROW_HEIGHT / 2.0), ROW_HEIGHT * 6.0);
    }
}
