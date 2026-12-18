use bevy::prelude::*;

use super::{D2SourceCodeTextArea, D2SourceState};
use crate::canvas::{CanvasArrow, CanvasShape};
use crate::ime_input::{ImeInputBox, ImeInputText};

pub fn on_canvas_shape_added(
    _trigger: On<Add<CanvasShape>>,
    all_shapes: Query<&CanvasShape>,
    all_arrows: Query<&CanvasArrow>,
    mut state: ResMut<D2SourceState>,
    mut area_q: Query<&mut ImeInputBox, With<D2SourceCodeTextArea>>,
    mut text_q: Query<&mut Text, With<ImeInputText>>,
    mut span_q: Query<&mut TextSpan>,
) {
    rebuild_d2_code(
        &all_shapes,
        &all_arrows,
        &mut state,
        &mut area_q,
        &mut text_q,
        &mut span_q,
    );
}

pub fn on_canvas_arrow_added(
    _trigger: On<Add<CanvasArrow>>,
    all_shapes: Query<&CanvasShape>,
    all_arrows: Query<&CanvasArrow>,
    mut state: ResMut<D2SourceState>,
    mut area_q: Query<&mut ImeInputBox, With<D2SourceCodeTextArea>>,
    mut text_q: Query<&mut Text, With<ImeInputText>>,
    mut span_q: Query<&mut TextSpan>,
) {
    rebuild_d2_code(
        &all_shapes,
        &all_arrows,
        &mut state,
        &mut area_q,
        &mut text_q,
        &mut span_q,
    );
}

fn rebuild_d2_code(
    all_shapes: &Query<&CanvasShape>,
    all_arrows: &Query<&CanvasArrow>,
    state: &mut ResMut<D2SourceState>,
    area_q: &mut Query<&mut ImeInputBox, With<D2SourceCodeTextArea>>,
    text_q: &mut Query<&mut Text, With<ImeInputText>>,
    span_q: &mut Query<&mut TextSpan>,
) {
    let mut lines: Vec<String> = all_shapes.iter().map(|s| s.to_string()).collect();

    for arrow in all_arrows.iter() {
        let arrow_str = arrow.to_string();
        if !arrow_str.is_empty() {
            lines.push(arrow_str);
        }
    }

    let d2_code = lines.join("\n");

    if state.code == d2_code {
        return;
    }
    state.code = d2_code.clone();

    let Ok(mut input) = area_q.single_mut() else {
        return;
    };

    input.value = d2_code.clone();
    input.blink_timer = 0.0;

    if let Ok(mut text) = text_q.get_mut(input.text_entity) {
        text.0 = d2_code;
    }
    if let Ok(mut tail) = span_q.get_mut(input.tail_entity) {
        tail.0.clear();
    }

    if input.focused {
        input.just_focused = true;
    }
}
