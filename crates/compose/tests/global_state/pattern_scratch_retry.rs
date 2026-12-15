#![cfg(not(target_arch = "wasm32"))]

use photocraft_color::{BlendMode, Color, ColorMode, PixelFormat, SampleType};
use photocraft_doc::pattern::Pattern;
use photocraft_doc::{Document, Effect, Fill, FxCommon, Layer, LayerContent};
use photocraft_geom::{Rect, Size};
use photocraft_raster::{Surface, spill};
use std::io::{Read, Seek, SeekFrom, Write};

/// Review of #24308: a pattern drawn below 12.5 % samples a blurred copy of its tile that is kept
/// across rendering calls. A render that reads the pattern while its scratch copy is unreadable
/// gets placeholder pixels; once the pixels read back, the next render shows the pattern again
/// instead of a kept blur of the placeholders.
#[test]
fn a_pattern_blur_made_from_unreadable_pixels_is_not_reused_after_they_recover() {
    let _scratch = crate::lock_scratch();
    spill::use_test_volume_space();
    let dir = std::env::temp_dir().join(format!("photocraft-compose-pattern-scratch-retry-{}", std::process::id()));
    spill::configure(Some(&dir), 1).unwrap();
    // Red diagonal lines on white, drawn at 5 %: every pixel shows their mean.
    let mut tile = Surface::new(PixelFormat::RGBA8);
    tile.fill_rect(Rect::new(0, 0, 16, 16), &[1.0, 1.0, 1.0, 1.0]);
    for y in 0..16 {
        for x in 0..16 {
            if (x + y) % 4 == 0 {
                tile.fill_rect(Rect::new(x, y, x + 1, y + 1), &[1.0, 0.0, 0.0, 1.0]);
            }
        }
    }
    let pattern = Pattern::new("lines", tile, 16, 16);
    let mut doc = Document::new("Overlay", Size::new(64, 64), ColorMode::Rgb, SampleType::U8);
    // A fill layer: its pixels never go to scratch, so only the pattern's can be unreadable.
    let mut layer = Layer::new("Grey", LayerContent::Fill(Fill::Solid(Color::rgb(0.5, 0.5, 0.5))));
    layer.effects.enabled = true;
    layer.effects.items.push(Effect::PatternOverlay {
        common: FxCommon::new(BlendMode::Normal, 1.0),
        name: pattern.name.clone(),
        id: pattern.id.clone(),
        scale: 0.05,
        angle: 0.0,
        link: true,
        phase: (0.0, 0.0),
    });
    doc.patterns.push(pattern);
    doc.layers.push(layer);
    let expected = photocraft_compose::flatten(&doc).px.clone();
    let grey_left = expected.iter().filter(|p| (p[1] - 0.5).abs() < 0.1).count();
    assert_eq!(grey_left, 0, "the overlay covers the grey layer");

    // Read the pattern again from its scratch copy, with the kept copies gone.
    photocraft_compose::purge_effect_cache();
    photocraft_compose::pattern::purge_prefilter_cache();
    spill::settle();
    assert_eq!(spill::stats().resident_bytes, 0);
    let mut file = spill::scratch_handle_for_tests().unwrap();
    file.seek(SeekFrom::Start(0)).unwrap();
    let mut good = Vec::new();
    file.read_to_end(&mut good).unwrap();
    file.seek(SeekFrom::Start(0)).unwrap();
    file.write_all(&vec![0; good.len()]).unwrap();
    file.sync_all().unwrap();
    let unreadable = photocraft_compose::flatten(&doc).px.clone();
    assert!(spill::check_integrity().is_err());
    assert_ne!(unreadable, expected, "the pattern was drawn from placeholder pixels");

    file.seek(SeekFrom::Start(0)).unwrap();
    file.write_all(&good).unwrap();
    file.sync_all().unwrap();
    for (_, tile) in doc.patterns[0].surface.tiles() {
        tile.try_bytes().unwrap();
    }
    assert!(spill::check_integrity().is_ok());
    assert_eq!(photocraft_compose::flatten(&doc).px, expected);
    photocraft_compose::purge_effect_cache();
    photocraft_compose::pattern::purge_prefilter_cache();
    drop((doc, file));
    spill::configure(None, 0).unwrap();
    let _ = std::fs::remove_dir_all(dir);
}
