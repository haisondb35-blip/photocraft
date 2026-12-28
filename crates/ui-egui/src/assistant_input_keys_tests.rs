//! Keys typed in the AI Assistant's message box stay in the box.
//!
//! Typed into the box, letters picked tools and Backspace or Delete deleted the selected layers: the window's
//! shortcuts took the keys the box should have had. Each test opens the pane, clicks in the box and types as a
//! keyboard does (a key press, then its text), then reads back the box and the document.

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use serde_json::json;

use crate::{PhotocraftApp, Services, Tool};

type H = Harness<'static, Box<PhotocraftApp>>;

/// A document with two layers besides its background, the top one selected, the Move tool on and the pane open.
fn harness() -> H {
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).with_pixels_per_point(1.0).with_step_dt(1.0 / 60.0).build_eframe(|cc| {
        PhotocraftApp::setup_context(&cc.egui_ctx, Default::default());
        let mut app = PhotocraftApp::with_context(cc.egui_ctx.clone(), photocraft_engine::Session::new(), Services::default());
        app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
        app.run("layer.new.layer", json!({"name": "One"})).unwrap();
        app.run("layer.new.layer", json!({"name": "Two"})).unwrap();
        app.ui.tool = Tool::Move;
        app.assistant_open = true;
        app
    });
    h.run_steps(5);
    h
}

fn layer_count(h: &H) -> usize {
    h.state().session.active().map_or(0, |d| d.doc.layers.len())
}

/// A mouse click in the box, as a person makes it.
fn click_the_box(h: &mut H) {
    use egui_kittest::kittest::NodeT;
    let rect =
        h.query_all_by_role(Role::MultilineTextInput).next().expect("the assistant's message box").accesskit_node().raw_bounds().expect("the box's bounds");
    let at = egui::pos2(((rect.x0 + rect.x1) / 2.0) as f32, ((rect.y0 + rect.y1) / 2.0) as f32);
    h.hover_at(at);
    h.run_steps(1);
    h.event(Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(1);
    h.event(Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

/// One key as a keyboard sends it: the press, the text it types (if any), the release.
fn type_key(h: &mut H, key: Key, text: Option<&str>) {
    h.event(Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: Modifiers::NONE });
    if let Some(text) = text {
        h.event(Event::Text(text.into()));
    }
    h.run_steps(1);
    h.event(Event::Key { key, physical_key: Some(key), pressed: false, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(1);
}

fn type_text(h: &mut H, text: &str) {
    for c in text.chars() {
        let key = Key::from_name(&c.to_ascii_uppercase().to_string()).unwrap_or(Key::Space);
        type_key(h, key, Some(&c.to_string()));
    }
}

#[test]
fn letters_typed_in_the_box_are_text_not_tool_keys() {
    let mut h = harness();
    let layers = layer_count(&h);
    click_the_box(&mut h);
    type_text(&mut h, "xoa bvmegt");
    assert_eq!(h.state().assistant.input, "xoa bvmegt", "every letter went into the box");
    assert_eq!(h.state().ui.tool, Tool::Move, "no letter picked a tool");
    assert_eq!(layer_count(&h), layers, "the layers are all there");
}

#[test]
fn backspace_and_delete_in_the_box_edit_the_text_not_the_layers() {
    let mut h = harness();
    let layers = layer_count(&h);
    click_the_box(&mut h);
    type_text(&mut h, "abc");
    type_key(&mut h, Key::Backspace, None);
    type_key(&mut h, Key::ArrowLeft, None);
    type_key(&mut h, Key::Delete, None);
    assert_eq!(h.state().assistant.input, "a", "Backspace and Delete edited the box");
    assert_eq!(layer_count(&h), layers, "no layer was deleted");
}
