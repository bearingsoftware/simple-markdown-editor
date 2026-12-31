//! A text backend with no font behind it, shared by the tests that need a laid-out document.
//!
//! One line per `\n`, one fixed-width glyph per character, at whole-pixel metrics. Enough for the
//! frame to have geometry to place, and predictable enough that a wrong position is arithmetic
//! rather than a rendering judgement call — which is what makes the renderer assertable on a CI
//! runner with no GPU and no fonts worth relying on.
//!
//! It reports no underlines. Where a rule sits and how thick it is come from a font's own metrics,
//! and there is no font here — so MDEDIT-73's rendering is verified against DirectWrite and by eye,
//! which is what its ticket says.

// Each integration test binary compiles this separately, so one of them not using a given helper is
// expected rather than a mistake.
#![allow(dead_code)]

use mdedit_offsets::{ByteOffset, ByteSpan, LayoutPos};
use mdedit_text::{
    FontFamily, FontId, FontSize, GlyphId, GlyphImage, GlyphKey, Layout, LayoutLine,
    PositionedGlyph, StyledRun, TextError, TextLayout,
};

pub const LINE_HEIGHT: f32 = 20.0;
pub const ASCENT: f32 = 16.0;
pub const ADVANCE: f32 = 8.0;
/// Where a tab advances to. DirectWrite's own default is 64px and this matches it, so a test's
/// arithmetic is the same arithmetic Windows does.
pub const TAB_STOP: f32 = 64.0;
/// Matches `MARGIN` in the editor. A test that hardcodes it would silently pass if it changed.
pub const MARGIN: f32 = 24.0;

/// A text backend with no font behind it: one line per `\n`, one fixed-width glyph per character.
///
/// Enough for the frame to have geometry to place, and predictable enough that a wrong offset is
/// arithmetic rather than a rendering judgement call.
#[derive(Default)]
pub struct Grid {
    /// How many chunks have been through the engine. The whole point of MDEDIT-17 is that this
    /// stays small however long the document is, so the tests assert on it directly.
    layouts: usize,
    /// Whether a private-use code point in a [`FontFamily::Icon`] run resolves. Off by default, so
    /// every test exercises the fallback unless it asks otherwise — see the comment on the glyph
    /// below.
    icon_font: bool,
    /// The `left` every rasterised glyph reports. Zero by default, which hides any code that adds or
    /// subtracts a bitmap offset the wrong way round.
    bearing: i32,
    /// Every single-run text laid out, with its size: what a cached label was, which the quads of a
    /// one-glyph-id grid cannot say.
    texts: Vec<(String, f32)>,
    /// Whether a glyph's id is its character, so that a frame's quads can be read back as text.
    lettered: bool,
    /// Every font size a glyph was laid out at while lettered.
    sizes: Vec<FontSize>,
}

impl Grid {
    pub fn new() -> Self {
        Self::default()
    }

    /// A grid on a machine that has the icon font: a private-use code point resolves, but **only in
    /// a run that asked for [`FontFamily::Icon`]**, as it does on Windows. That condition is the
    /// point. Without it a caller that forgot to ask for the icon family would pass here and draw
    /// `.notdef` there (MDEDIT-174's surviving mutant).
    pub fn with_icon_font() -> Self {
        Self {
            icon_font: true,
            ..Self::default()
        }
    }

    pub fn with_bearing(bearing: i32) -> Self {
        Self {
            bearing,
            ..Self::default()
        }
    }

    /// A grid whose frame can be read: see [`Grid::lettered_keys`].
    pub fn lettered() -> Self {
        Self {
            lettered: true,
            ..Self::default()
        }
    }

    /// The key `character` would have been drawn with, once per size seen.
    pub fn lettered_keys(&self, character: char) -> impl Iterator<Item = GlyphKey> + '_ {
        let id = u16::try_from(u32::from(character)).unwrap_or(1);
        self.sizes.iter().map(move |&size| GlyphKey {
            font: FontId::new(0),
            glyph: GlyphId::new(id),
            size,
        })
    }

    pub fn layouts(&self) -> usize {
        self.layouts
    }

    pub fn texts(&self) -> &[(String, f32)] {
        &self.texts
    }
}

impl TextLayout for Grid {
    fn layout(&mut self, runs: &[StyledRun<'_>], max_width: f32) -> Result<Layout, TextError> {
        self.layouts += 1;
        if let [run] = runs {
            self.texts
                .push((run.text.to_string(), run.style.size.get()));
        }
        let mut lines: Vec<LayoutLine> = Vec::new();
        let mut pen_x = 0.0;
        let mut row = 0usize;
        // Set by a `\r`, so the `\n` of a CRLF does not break the line a second time.
        let mut after_cr = false;

        for run in runs {
            for (index, character) in run.text.char_indices() {
                // **No terminator gets a glyph, and a lone `\r` ends a line.** Measured on
                // DirectWrite under MDEDIT-113: `"ab\ncd"`, `"ab\rcd"` and `"ab\r\ncd"` all lay out
                // to two lines with four glyphs, none of them the terminator. This used to shape a
                // `\r` like any other character, which made the stub the only place in the editor
                // where a CR occupied a cell — and `view::ending_before` existed to paper over
                // exactly that difference.
                if matches!(character, '\n' | '\r') {
                    let second_half_of_crlf = character == '\n' && after_cr;
                    after_cr = character == '\r';
                    if second_half_of_crlf {
                        continue;
                    }
                    // An empty line still occupies one, so push it before moving on.
                    while lines.len() <= row {
                        lines.push(new_line(lines.len()));
                    }
                    row += 1;
                    pen_x = 0.0;
                    continue;
                }
                after_cr = false;
                // **A tab is an advance to a stop, and a control gets nothing at all** (MDEDIT-124).
                // Measured on DirectWrite under MDEDIT-113: `"a\tb"` shapes two glyphs with the `b`
                // at a stop, `"ab\u{1}c"` drops the control and gives it no advance, and a space is
                // shaped like any other character.
                //
                // This stub used to give every character a glyph, which is why no test could see
                // that Show Whitespace never marked an interior tab: there was always a cell to
                // assert against. Correcting it here is what makes the marking tests exercise the
                // path that actually runs on Windows.
                if character == '\t' {
                    while lines.len() <= row {
                        lines.push(new_line(lines.len()));
                    }
                    pen_x = ((pen_x / TAB_STOP).floor() + 1.0) * TAB_STOP;
                    continue;
                }
                if character < ' ' || character == '\u{7f}' {
                    while lines.len() <= row {
                        lines.push(new_line(lines.len()));
                    }
                    continue;
                }
                // Wrapping, crudely: at the character rather than at a word boundary, which is
                // wrong for prose and exactly right for a test — a row break happens at a position
                // arithmetic can predict. Without it nothing that only happens on a wrapped line
                // could be tested at all.
                if pen_x + ADVANCE > max_width && pen_x > 0.0 {
                    row += 1;
                    pen_x = 0.0;
                }
                while lines.len() <= row {
                    lines.push(new_line(lines.len()));
                }
                // A substituted run's text is not the buffer's, so its own byte indices address
                // nothing: every glyph of it reports where the run starts, collapsed. See
                // `StyledRun::substituted`.
                let start = if run.substituted {
                    run.source.start().get()
                } else {
                    run.source.start().get() + index
                };
                let extent = if run.substituted {
                    0
                } else {
                    character.len_utf8()
                };
                let baseline = lines[row].baseline;
                if self.lettered && !self.sizes.contains(&run.style.size) {
                    self.sizes.push(run.style.size);
                }
                lines[row].glyphs.push(PositionedGlyph {
                    key: GlyphKey {
                        font: FontId::new(0),
                        // **A private-use code point is `.notdef` here, and that is a simulation
                        // rather than a shortcut.** This grid has no icon font — nothing does off
                        // Windows — so MDEDIT-92's `U+E8DD` has to come back the way it would on a
                        // machine without Segoe Fluent Icons, or every test in this crate would
                        // exercise the icon path and none would exercise the fallback that exists
                        // for exactly that machine. The real font is asked in `tests/icons.rs`;
                        // `Grid::with_icon_font` is the machine that has it.
                        glyph: if ('\u{E000}'..='\u{F8FF}').contains(&character)
                            && !(self.icon_font && run.style.family == FontFamily::Icon)
                        {
                            GlyphId::new(0)
                        } else if character == '\u{2026}' {
                            // Its own glyph, so a test can tell an ellipsis drawn from a letter drawn.
                            GlyphId::new(2)
                        } else if self.lettered {
                            GlyphId::new(u16::try_from(u32::from(character)).unwrap_or(1))
                        } else {
                            GlyphId::new(1)
                        },
                        size: run.style.size,
                    },
                    pos: LayoutPos::new(pen_x, baseline),
                    advance: ADVANCE,
                    source: ByteSpan::new(ByteOffset::new(start), ByteOffset::new(start + extent)),
                });
                pen_x += ADVANCE;
            }
        }
        // **Empty input lays out to nothing**, as DirectWrite does — `Layout::default()`, no lines
        // at all. This used to fabricate line 0 for it, and MDEDIT-81 is what that hid: a new
        // document drew no caret, because `caret_position` gave up on `lines.get(0)` and the stub
        // never let a test see it. `crates/text-dwrite/tests/layout.rs` pins the real behaviour;
        // this is the stub agreeing with it.
        if runs.iter().all(|run| run.text.is_empty()) {
            return Ok(Layout::default());
        }
        while lines.len() <= row {
            lines.push(new_line(lines.len()));
        }
        Ok(Layout { lines })
    }

    fn rasterize(
        &mut self,
        _key: GlyphKey,
        _scale_factor: f32,
    ) -> Result<Option<GlyphImage>, TextError> {
        Ok(Some(GlyphImage {
            width: 1,
            height: 1,
            left: self.bearing,
            top: -1,
            coverage: vec![255],
        }))
    }

    fn font_name(&self, _font: FontId) -> Option<String> {
        Some("grid".to_owned())
    }
}

fn new_line(row: usize) -> LayoutLine {
    #[allow(
        clippy::cast_precision_loss,
        reason = "row counts in a test document are small"
    )]
    let row = row as f32;
    LayoutLine {
        baseline: row * LINE_HEIGHT + ASCENT,
        height: LINE_HEIGHT,
        glyphs: Vec::new(),
        rules: Vec::new(),
    }
}

/// Asserts a hairline quad of colour `line` frames `panel` one logical pixel proud on every side.
///
/// A relation rather than a magnitude, and meant to be called at a scale other than one: at one,
/// `x * scale` and `x / scale` are the same number and half the arithmetic is invisible.
pub fn assert_halo(
    quads: &[mdedit_app::gpu::QuadInstance],
    panel: &mdedit_app::gpu::QuadInstance,
    line: [f32; 4],
    scale: f32,
) {
    let [x, y, width, height] = panel.rect;
    let wanted = [
        x - scale,
        y - scale,
        width + 2.0 * scale,
        height + 2.0 * scale,
    ];
    assert!(
        quads
            .iter()
            .any(|quad| quad.colour == line && quad.rect == wanted),
        "no hairline {wanted:?} around the panel {:?} at scale {scale}",
        panel.rect
    );
}
