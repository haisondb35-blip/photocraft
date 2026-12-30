//! Photoshop has no smart filter for most Image › Adjustments (Color Balance, Vibrance, Photo
//! Filter…), so a PSD can't hold them on a smart object. When such adjustments end the filter
//! stack, a clipped adjustment layer right above the smart object gives the same pixels and stays
//! editable in Photoshop. Before a PSD save, the copy being written gets those layers, and the
//! smart object's pixels are rendered without them.

use photocraft_doc::{Document, Layer, LayerContent, LayerId, SmartFilter};

const PREFIX: &str = "image.adjustments.";

/// Whether `path` (or a bare format name such as `psd`) is written as a PSD.
pub(super) fn is_psd_path(path: &str) -> bool {
    let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or(path);
    matches!(ext.to_ascii_lowercase().as_str(), "psd" | "psb" | "psdt")
}

/// A copy of `doc` with trailing adjustment smart filters PSD can't hold moved to clipped
/// adjustment layers, and a note for each; `None` when there is nothing to move.
pub(super) fn with_clipped_adjustments(doc: &Document) -> Option<(Document, Vec<String>)> {
    let ids: Vec<LayerId> = doc.walk().into_iter().filter(|(_, _, l)| movable(l, doc) > 0).map(|(_, _, l)| l.id).collect();
    if ids.is_empty() {
        return None;
    }
    let mut out = doc.clone();
    let mut notes = Vec::new();
    for id in ids {
        let Some(layer) = doc.layer(id) else { continue };
        let LayerContent::Smart(sm) = &layer.content else { continue };
        let first = sm.smart_filters.len() - movable(layer, doc);
        let mut adjustments = Vec::new();
        for f in &sm.smart_filters[first..] {
            let Some(adj) = adjustment(f, doc) else { break };
            adjustments.push((f, adj));
        }
        if adjustments.len() != sm.smart_filters.len() - first {
            continue;
        }
        // The object's own pixels without the moved filters; an unavailable source keeps the
        // filters (and PSD's warning) rather than writing pixels that lack them.
        let Ok(Some(below)) = crate::smart_cmds::render_below_filter(doc, sm, first) else { continue };
        if let Some(l) = out.layer_mut(id)
            && let LayerContent::Smart(sm) = &mut l.content
        {
            sm.smart_filters.truncate(first);
            sm.cache = Some(below);
        }
        let mut above = id;
        for (f, adj) in adjustments {
            let label = adj.label().to_string();
            let mut clipped = Layer::new(label.clone(), LayerContent::Adjustment(adj));
            clipped.clipped = true;
            clipped.visible = f.visible;
            above = out.insert_above(Some(above), clipped);
            notes.push(format!(
                "layer \"{}\": smart filter {label} was written as a {label} adjustment layer clipped to it, as Photoshop has no {label} smart filter",
                layer.name
            ));
        }
    }
    Some((out, notes))
}

/// How many filters at the end of `l`'s smart filter stack are adjustments PSD can only hold as
/// clipped adjustment layers, when such layers give the same result; 0 otherwise.
fn movable(l: &Layer, doc: &Document) -> usize {
    let LayerContent::Smart(sm) = &l.content else { return 0 };
    // A filter mask that hides anything (an all-white one with no tiles is the default and changes nothing), a clipped object, layer effects or Blend If would mix the result differently.
    let effects = l.effects.enabled && l.effects.items.iter().any(|e| e.enabled());
    // Inside a frame, a layer inserted beside it would clip to the frame instead.
    let in_frame = doc.insertion_path(l.id) != doc.path_of(l.id);
    if !sm.filters_enabled
        || sm.filter_mask.as_ref().is_some_and(|m| m.surface.tile_count() != 0 || m.surface.default_pixel().first() != Some(&1.0))
        || l.clipped
        || effects
        || l.blend_if != photocraft_doc::BlendIf::default()
        || in_frame
    {
        return 0;
    }
    sm.smart_filters.iter().rev().take_while(|f| writes_as_layer(f) && adjustment(f, doc).is_some()).count()
}

/// An adjustment smart filter at Normal 100% that PSD has no smart filter for.
fn writes_as_layer(f: &SmartFilter) -> bool {
    f.command.starts_with(PREFIX) && f.blend == photocraft_color::BlendMode::Normal && f.opacity >= 1.0 && photocraft_io::smart_map::item_for_filter(f).is_err()
}

/// The adjustment layer content the filter applies, read as the command reads its params.
fn adjustment(f: &SmartFilter, doc: &Document) -> Option<photocraft_doc::Adjustment> {
    let kind = f.command.strip_prefix(PREFIX)?;
    let adj = crate::adjust_params::from_command_params(kind, &f.params, None, doc.mode).ok()?;
    Some(crate::adjust_params::image_adjustment(adj))
}
