use bevy::prelude::*;

use super::{
    AddShapeDraft, AddShapeErrorText, AddShapeIconInput, AddShapeIdInput, AddShapeModalOverlay,
    AddShapeNameInput, CancelAddShapeEvent, ConfirmAddShapeEvent,
};
use crate::canvas::action::CanvasAction;
use crate::canvas::{CanvasShape, ShapeSpawnCounter};
use crate::ime_input::ImeInputBox;
use crate::ui::dropdown::{DropdownPortal, close_all_dropdowns};
use crate::windows::safe_despawn;

pub(super) fn on_cancel_modal(
    _trigger: On<CancelAddShapeEvent>,
    mut commands: Commands,
    modal_q: Query<Entity, With<AddShapeModalOverlay>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    close_all_dropdowns(&mut portal_q, None);
    for e in &modal_q {
        safe_despawn(&mut commands, e);
    }
}

pub(super) fn on_create_shape(
    _trigger: On<ConfirmAddShapeEvent>,
    mut commands: Commands,
    mut counter: ResMut<ShapeSpawnCounter>,
    draft: Res<AddShapeDraft>,
    modal_q: Query<Entity, With<AddShapeModalOverlay>>,
    modal_input_q: Query<&ImeInputBox, With<AddShapeNameInput>>,
    modal_id_input_q: Query<&ImeInputBox, With<AddShapeIdInput>>,
    modal_icon_input_q: Query<&ImeInputBox, With<AddShapeIconInput>>,
    shapes_q: Query<&CanvasShape>,
    future: Query<&crate::canvas::future::FutureShape>,
    mut node_queries: ParamSet<(
        Query<(&mut Text, &mut Node), With<AddShapeErrorText>>,
        Query<(&mut Node, &DropdownPortal)>,
    )>,
) {
    let raw_id = modal_id_input_q
        .iter()
        .next()
        .map(|b| b.value.as_str())
        .unwrap_or("");

    // 過濾換行並將空白轉為底線，確保 D2 ID 乾淨無空白
    let clean_id: String = raw_id
        .trim()
        .chars()
        .filter(|c| !matches!(c, '\n' | '\r'))
        .map(|c| if c.is_whitespace() { '_' } else { c })
        .collect();

    if clean_id.is_empty() || clean_id.contains('.') {
        if let Ok((mut t, mut n)) = node_queries.p0().single_mut() {
            t.0 = "Enter a shape ID without dots. Use Parent Container for nesting.".into();
            n.display = Display::Flex;
        }
        return;
    }

    if shapes_q.iter().any(|s| s.id == clean_id) || future.iter().any(|s| s.shape.id == clean_id) {
        if let Ok((mut t, mut n)) = node_queries.p0().single_mut() {
            t.0 = format!("ID \"{clean_id}\" already exists.");
            n.display = Display::Flex;
        }
        return;
    }

    use crate::canvas::shape::{BasicShapeKind, ShapeKind};
    let mut shape_kind = ShapeKind::from_d2(draft.kind);

    let raw_icon = modal_icon_input_q
        .iter()
        .next()
        .map(|b| b.value.replace(['\n', '\r'], "").trim().to_string())
        .unwrap_or_default();

    if let ShapeKind::Basic(b) = &mut shape_kind
        && b.kind == BasicShapeKind::Image
        && raw_icon.is_empty()
    {
        if let Ok((mut t, mut n)) = node_queries.p0().single_mut() {
            t.0 = "Icon URL is required for image shape.".into();
            n.display = Display::Flex;
        }
        return;
    }

    let raw_label = modal_input_q
        .iter()
        .next()
        .map(|b| b.value.replace(['\n', '\r'], "").trim().to_string())
        .unwrap_or_default();

    let display_label = if raw_label.is_empty() {
        clean_id.clone()
    } else {
        raw_label
    };

    let idx = counter.0;
    counter.0 += 1;

    let offset = (idx % 6) as f32 * 28.0 - 60.0;
    let mut shape = CanvasShape::new(clean_id, display_label, shape_kind);
    if let ShapeKind::Basic(b) = &mut shape.kind
        && b.kind == BasicShapeKind::Image
    {
        b.icon = Some(raw_icon);
    }
    commands.queue(CanvasAction::AddShape {
        shape,
        position: Vec2::new(offset, -offset * 0.6),
    });
    close_all_dropdowns(&mut node_queries.p1(), None);
    for e in &modal_q {
        safe_despawn(&mut commands, e);
    }
}
