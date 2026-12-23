use crate::ui::color::{self, Paint};
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use vut::widgets::slider::{SliderFill, SliderThumb, SliderValueText};
use vut::{SliderState, ToggleSwitchState};

use crate::canvas::CanvasShape;

use crate::ime_input::ImeInputBox;

use super::{EditorField, ShapeEditorScrollBody, ShapeEditorWindow};

pub(super) fn sync_shape_editor_readouts(
    slider_q: Query<(Entity, &SliderState, Has<super::FontSizeSlider>), Changed<SliderState>>,
    children_q: Query<&Children>,
    mut text_q: Query<&mut Text, With<SliderValueText>>,
    mut fill_q: Query<&mut Node, (With<SliderFill>, Without<SliderThumb>)>,
    mut thumb_q: Query<&mut Node, (With<SliderThumb>, Without<SliderFill>)>,
) {
    for (slider_ent, state, font) in &slider_q {
        let span = (state.max - state.min).max(f32::EPSILON);
        let ratio = ((state.current - state.min) / span).clamp(0.0, 1.0);
        let pct = ratio * 100.0;
        let formatted_val = if font && state.current.round() == super::AUTO_FONT {
            "Auto".into()
        } else {
            format!("{:.0}", state.current.round())
        };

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

pub(super) fn scroll_shape_editor_body(
    mut wheel_evr: MessageReader<MouseWheel>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut body_q: Query<
        (&ComputedNode, &UiGlobalTransform, &mut ScrollPosition),
        With<ShapeEditorScrollBody>,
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

pub(super) fn read_appearance(
    draft: &mut CanvasShape,
    colors: &color::Fields,
    sizes: &Query<&SliderState, With<super::FontSizeSlider>>,
) -> Result<(), &'static str> {
    if let Ok(slider) = sizes.single() {
        let size = slider.current.round() as u8;
        draft.font.size = (size >= 8).then_some(size);
    }
    draft.font.color = color::read(colors, Paint::Font)?;
    if let super::ShapeKind::Basic(shape) = &mut draft.kind {
        shape.style.fill = color::read(colors, Paint::Fill)?;
        shape.style.stroke = color::read(colors, Paint::Stroke)?;
    }
    Ok(())
}

pub(super) fn sync_editor_to_canvas_shape(
    colors: color::Fields,
    font_size: Query<&SliderState, With<super::FontSizeSlider>>,
    mut commands: Commands,
    ed_q: Query<&ShapeEditorWindow>,
    sizes: Query<(&super::dimensions::Axis, &ImeInputBox)>,
    fields_q: Query<(
        &EditorField,
        Option<&ImeInputBox>,
        Option<&ToggleSwitchState>,
        Option<&SliderState>,
    )>,
    shapes: Query<&CanvasShape>,
) {
    let Ok(ed) = ed_q.single() else {
        return;
    };
    let Ok(before) = shapes.get(ed.shape_entity) else {
        return;
    };
    let mut draft = before.clone();
    if let Ok(dims) = super::dimensions::read(&sizes, &draft.kind) {
        draft.dimensions = dims;
    }
    // Keep the last valid preview while the user is typing a partial HEX value.
    if read_appearance(&mut draft, &colors, &font_size).is_err() {
        return;
    }
    if let super::ShapeKind::Basic(shape) = &mut draft.kind {
        for (field, input, toggle, slider) in &fields_q {
            match field {
                EditorField::Label => {
                    if let Some(b) = input {
                        let trimmed = b.value.replace(['\n', '\r'], "").trim().to_string();
                        if !trimmed.is_empty() {
                            draft.label = trimmed;
                        }
                    }
                }
                EditorField::Icon => {
                    if let Some(b) = input {
                        let trimmed = b.value.replace(['\n', '\r'], "").trim().to_string();
                        shape.icon = (!trimmed.is_empty()).then_some(trimmed);
                    }
                }
                EditorField::StrokeWidthSlider => {
                    if let Some(s) = slider {
                        let v = s.current.round() as u8;
                        shape.style.stroke_width = (v > 0).then_some(v);
                    }
                }
                EditorField::StrokeDashSlider => {
                    if let Some(s) = slider {
                        let v = s.current.round() as u8;
                        shape.style.stroke_dash = (v > 0).then_some(v);
                    }
                }
                EditorField::RadiusSlider => {
                    if let Some(s) = slider {
                        let v = s.current.round() as u8;
                        shape.style.border_radius = (v > 0).then_some(v);
                    }
                }
                EditorField::ShadowToggle => {
                    shape.style.shadow = toggle.is_some_and(|t| t.is_on);
                }
                EditorField::ThreeDToggle => {
                    shape.style.three_d = toggle.is_some_and(|t| t.is_on);
                }
            }
        }

        shape.style.sanitize_for_kind(&shape.kind);
    }
    if draft != *before {
        commands.queue(|world: &mut World| {
            let mut q = world.query_filtered::<&mut Node, With<super::ShapeEditorErrorText>>();
            for mut node in q.iter_mut(world) {
                node.display = Display::None;
            }
        });
        commands.queue(crate::canvas::action::CanvasAction::PreviewShape(
            ed.shape_entity,
            draft,
        ));
    }
}
