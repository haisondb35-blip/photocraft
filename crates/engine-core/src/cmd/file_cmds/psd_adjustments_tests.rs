//! A Color Balance smart filter, which Photoshop has no smart filter for, reaches a PSD as a
//! clipped Color Balance adjustment layer with the same look instead of being dropped.

use photocraft_doc::{Adjustment, LayerContent};
use serde_json::json;

fn sample(s: &mut crate::Session) -> [f64; 3] {
    let point = s.execute("document.sampleColor", json!({"x": 1, "y": 1})).unwrap();
    std::array::from_fn(|c| point[c].as_f64().unwrap())
}

#[test]
fn a_color_balance_smart_filter_is_saved_as_a_clipped_adjustment_layer() {
    let mut s = crate::session();
    s.execute("file.new", json!({"width": 4, "height": 4, "depth": 8, "mode": "rgb"})).unwrap();
    s.edit("Gray", |doc, active| {
        let rect = doc.bounds();
        let surface = doc.layer_mut(active.unwrap()).unwrap().surface_mut().unwrap();
        let format = surface.format();
        let pixels: Vec<_> = (0..16).flat_map(|_| photocraft_raster::from_rgba(&format, [0.5, 0.5, 0.5, 1.0])).collect();
        surface.write_region(rect, &pixels);
        Ok(())
    })
    .unwrap();
    s.execute("layer.smartObjects.convertToSmartObject", json!({})).unwrap();
    let plain = sample(&mut s);
    s.execute("image.adjustments.colorBalance", json!({"midtones": [60, 0, -40]})).unwrap();
    let balanced = sample(&mut s);
    assert_ne!(plain, balanced, "the smart filter changes the colour");

    let doc = s.active().unwrap().doc.clone();
    let (bytes, warnings) = super::save::encode(&doc, "balanced.psd", None::<f64>).unwrap();
    assert!(!warnings.iter().any(|w| w.contains("was not written")), "{warnings:?}");
    assert_eq!(s.active().unwrap().doc, doc, "the open document is left as it was");

    let opened = photocraft_io::import("balanced.psd", &bytes).unwrap().document;
    let layers: Vec<_> = opened.walk().into_iter().map(|(_, _, l)| l.clone()).collect();
    let smart =
        layers.iter().position(|l| matches!(&l.content, LayerContent::Smart(sm) if sm.smart_filters.is_empty())).expect("smart object without the filter");
    let above = layers.get(smart + 1).expect("a layer above the smart object");
    assert!(above.clipped && matches!(above.content, LayerContent::Adjustment(Adjustment::ColorBalance { .. })), "{:?}", above.content);

    let mut reopened = crate::session();
    reopened.add_document(opened, None);
    let after = sample(&mut reopened);
    assert!(after.iter().zip(balanced).all(|(a, b)| (a - b).abs() < 2.0 / 255.0), "{after:?} vs {balanced:?}");
}
