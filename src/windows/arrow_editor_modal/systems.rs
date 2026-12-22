use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use vut::widgets::slider::{SliderFill, SliderThumb, SliderValueText};
use vut::{ColorPickerState, SliderState, ToggleSwitchState};

use super::{ArrowEditorField, ArrowEditorScrollBody, ArrowEditorWindow};
use crate::canvas::CanvasArrow;
use crate::ime_input::ImeInputBox;

pub(super) fn block_enter_when_arrow_editor_open(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    win_q: Query<(), With<ArrowEditorWindow>>,
) {
    if !win_q.is_empty() {
        keys.clear_just_pressed(KeyCode::Enter);
        keys.clear_just_pressed(KeyCode::NumpadEnter);
        keys.release(KeyCode::Enter);
        keys.release(KeyCode::NumpadEnter);
    }
}

pub(super) fn enforce_single_line_arrow_label(
    mut q: Query<(Entity, &ArrowEditorField, &mut ImeInputBox)>,
    children_q: Query<&Children>,
    mut text_q: Query<&mut Text>,
    mut span_q: Query<&mut TextSpan>,
) {
    for (root_ent, field, mut box_val) in &mut q {
        if !matches!(field, ArrowEditorField::Label) {
            continue;
        }
        if box_val.value.contains(['\n', '\r']) {
            box_val.value = box_val.value.replace(['\n', '\r'], "");
        }
        let mut stack = vec![root_ent];
        while let Some(curr) = stack.pop() {
            if let Ok(mut t) = text_q.get_mut(curr) {
                if t.0.contains(['\n', '\r']) {
                    t.0 = t.0.replace(['\n', '\r'], "");
                }
            }
            if let Ok(mut s) = span_q.get_mut(curr) {
                if s.0.contains(['\n', '\r']) {
                    s.0 = s.0.replace(['\n', '\r'], "");
                }
            }
            if let Ok(kids) = children_q.get(curr) {
                stack.extend(kids.iter());
            }
        }
    }
}

pub(super) fn scroll_arrow_editor_body(
    mut wheel_evr: MessageReader<MouseWheel>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut body_q: Query<
        (&ComputedNode, &UiGlobalTransform, &mut ScrollPosition),
        With<ArrowEditorScrollBody>,
    >,
) {
    let mut delta_y = 0.0;
    for ev in wheel_evr.read() {
        let dy = match ev.unit {
            MouseScrollUnit::Line => ev.y * 28.0,
            MouseScrollUnit::Pixel => ev.y,
        };
        delta_y -= dy;
    }
    if delta_y == 0.0 {
        return;
    }
    let Ok(win) = windows.single() else {
        return;
    };
    let Some(cursor) = win.cursor_position() else {
        return;
    };

    for (computed, tf, mut scroll) in &mut body_q {
        let inv_scale = computed.inverse_scale_factor();
        let center = tf.translation * inv_scale;
        let half = computed.size() * inv_scale * 0.5;
        if cursor.x >= center.x - half.x
            && cursor.x <= center.x + half.x
            && cursor.y >= center.y - half.y
            && cursor.y <= center.y + half.y
        {
            let max_scroll = ((computed.content_size().y - computed.size().y) * inv_scale).max(0.0);
            scroll.y = (scroll.y + delta_y).clamp(0.0, max_scroll);
        }
    }
}

pub(super) fn sync_arrow_editor_readouts(
    slider_q: Query<(Entity, &SliderState), Changed<SliderState>>,
    children_q: Query<&Children>,
    mut text_q: Query<&mut Text, With<SliderValueText>>,
    mut fill_q: Query<&mut Node, (With<SliderFill>, Without<SliderThumb>)>,
    mut thumb_q: Query<&mut Node, (With<SliderThumb>, Without<SliderFill>)>,
) {
    for (slider_ent, state) in &slider_q {
        let span = (state.max - state.min).max(f32::EPSILON);
        let ratio = ((state.current - state.min) / span).clamp(0.0, 1.0);
        let pct = ratio * 100.0;
        let formatted_val = format!("{:.0}", state.current.round());

        let mut stack = vec![slider_ent];
        while let Some(curr) = stack.pop() {
            if let Ok(mut txt) = text_q.get_mut(curr) {
                if txt.0 != formatted_val {
                    txt.0 = formatted_val.clone();
                }
            }
            if let Ok(mut fill_node) = fill_q.get_mut(curr) {
                fill_node.width = Val::Percent(pct);
            }
            if let Ok(mut thumb_node) = thumb_q.get_mut(curr) {
                thumb_node.left = Val::Percent(pct);
            }
            if let Ok(kids) = children_q.get(curr) {
                stack.extend(kids.iter());
            }
        }
    }
}

pub(super) fn sync_editor_to_canvas_arrow(
    mut commands: Commands,
    ed_q: Query<&ArrowEditorWindow>,
    fields_q: Query<(
        &ArrowEditorField,
        Option<&ImeInputBox>,
        Option<&ToggleSwitchState>,
        Option<&ColorPickerState>,
        Option<&SliderState>,
    )>,
    arrows: Query<&CanvasArrow>,
) {
    let Ok(ed) = ed_q.single() else {
        return;
    };
    let Ok(before) = arrows.get(ed.arrow_entity) else {
        return;
    };
    let mut arrow = before.clone();
    let mut stroke_on = false;
    let mut stroke_hex = None;

    for (field, input, toggle, color, slider) in &fields_q {
        match field {
            ArrowEditorField::Label => {
                if let Some(b) = input {
                    let trimmed = b.value.replace(['\n', '\r'], "").trim().to_string();
                    arrow.label = (!trimmed.is_empty()).then_some(trimmed);
                }
            }
            ArrowEditorField::StrokeToggle => {
                stroke_on = toggle.is_some_and(|t| t.is_on);
            }
            ArrowEditorField::StrokePicker => {
                stroke_hex = color.map(|c| c.color.to_rgba().to_hex_string());
            }
            ArrowEditorField::StrokeWidthSlider => {
                if let Some(s) = slider {
                    let v = s.current.round() as u8;
                    arrow.style.stroke_width = (v > 0).then_some(v);
                }
            }
            ArrowEditorField::AnimatedToggle => {
                arrow.style.animated = toggle.is_some_and(|t| t.is_on);
            }
        }
    }

    arrow.style.stroke = if stroke_on { stroke_hex } else { None };

    let changed = arrow.label != before.label
        || arrow.direction != before.direction
        || arrow.style != before.style;

    if changed {
        commands.queue(crate::canvas::action::CanvasAction::PreviewArrow(
            ed.arrow_entity,
            arrow,
        ));
    }
}
