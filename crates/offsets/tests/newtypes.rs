//! The raw values the newtypes wrap come back out unchanged, and display in the form the
//! diagnostics expect.

#![allow(clippy::float_cmp)]

use mdedit_offsets::{BlockId, ByteOffset, CharOffset, LayoutPos, LineIndex};

#[test]
fn each_newtype_returns_the_value_it_wraps() {
    assert_eq!(CharOffset::new(7).get(), 7);
    assert_eq!(LineIndex::new(7).get(), 7);
    assert_eq!(BlockId::new(7).get(), 7);
}

#[test]
fn offsets_display_as_plain_numbers() {
    assert_eq!(ByteOffset::new(42).to_string(), "42");
}

#[test]
fn a_block_displays_with_its_index() {
    assert_eq!(BlockId::new(3).to_string(), "block#3");
}

#[test]
fn a_layout_position_displays_as_a_pair() {
    assert_eq!(LayoutPos::new(1.5, 2.0).to_string(), "(1.5, 2)");
}

#[test]
fn physical_pixels_scale_each_axis_independently() {
    // Distinct results for multiply, add and divide, so no single-axis mutant agrees with the answer.
    assert_eq!(LayoutPos::new(3.0, 5.0).to_physical(2.0), (6.0, 10.0));
}
