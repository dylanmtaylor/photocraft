//! The blurred pattern copies kept across rendering calls are a process-wide cache that Purge All
//! reports and releases (review of #24308).
use photocraft_compose::pattern::{self, Placement, Tile};
use photocraft_doc::pattern::Pattern;
use photocraft_doc::{PixelFormat, Rect, Surface};
use photocraft_engine::Session;
use serde_json::json;

#[test]
fn purge_all_is_enabled_by_kept_pattern_blurs_and_releases_them() {
    let _caches = crate::lock(&crate::PROCESS);
    crate::purge_all_caches();
    let mut session = Session::new();
    assert!(!session.is_enabled("edit.purge.all"));

    let mut stripes = Surface::new(PixelFormat::RGBA8);
    stripes.fill_rect(Rect::new(0, 0, 4, 8), &[1.0, 0.0, 0.0, 1.0]);
    let tile = Tile::new(&Pattern::new("stripes", stripes, 8, 8)).unwrap();
    // At 5 % the taps read a blurred copy of the tile, kept for the next rendering call.
    let place = Placement::new(Rect::EMPTY, false, (0.0, 0.0), 0.05, 0.0);
    let _ = tile.sample_area(&place, 0.5, 0.5);
    drop(tile);
    let kept = pattern::prefilter_cache_bytes();
    assert!(kept > 0, "the blurred copy is kept after the call");
    assert!(session.is_enabled("edit.purge.all"), "only the pattern blur cache enables purge");

    let result = session.execute("edit.purge.all", json!({})).unwrap();
    assert_eq!(result["purged"], json!(["pattern blur cache"]));
    assert_eq!(result["bytes"].as_u64(), Some(kept as u64));
    assert_eq!(pattern::prefilter_cache_bytes(), 0);
    assert!(!session.is_enabled("edit.purge.all"));
}
