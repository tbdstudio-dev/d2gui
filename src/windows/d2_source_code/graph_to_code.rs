use bevy::prelude::*;

use super::{D2SourceCodeTextArea, D2SourceState};
use crate::canvas::{CanvasArrow, CanvasDirection, CanvasShape, CanvasVars};
use crate::ime_input::{ImeInputBox, ImeInputText};

pub fn build_d2_source_string(
    all_dirs: &Query<&CanvasDirection>,
    all_vars: &Query<&CanvasVars>,
    all_shapes: &Query<&CanvasShape>,
    all_arrows: &Query<&CanvasArrow>,
) -> String {
    let mut lines: Vec<String> = Vec::new();

    for dir in all_dirs {
        lines.push(dir.to_string());
    }
    for vars in all_vars {
        lines.push(vars.to_string());
    }
    for shape in all_shapes {
        lines.push(shape.to_string());
    }
    for arrow in all_arrows {
        let s = arrow.to_string();
        if !s.is_empty() {
            lines.push(s);
        }
    }

    lines.join("\n")
}

pub fn rebuild_d2_code(
    all_dirs: &Query<&CanvasDirection>,
    all_vars: &Query<&CanvasVars>,
    all_shapes: &Query<&CanvasShape>,
    all_arrows: &Query<&CanvasArrow>,
    state: &mut D2SourceState,
    area_q: &mut Query<&mut ImeInputBox, With<D2SourceCodeTextArea>>,
    text_q: &mut Query<&mut Text, With<ImeInputText>>,
    span_q: &mut Query<&mut TextSpan>,
) {
    let d2_code = build_d2_source_string(all_dirs, all_vars, all_shapes, all_arrows);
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

pub fn on_canvas_shape_added(
    _trigger: On<Add<CanvasShape>>,
    all_dirs: Query<&CanvasDirection>,
    all_vars: Query<&CanvasVars>,
    all_shapes: Query<&CanvasShape>,
    all_arrows: Query<&CanvasArrow>,
    mut state: ResMut<D2SourceState>,
    mut area_q: Query<&mut ImeInputBox, With<D2SourceCodeTextArea>>,
    mut text_q: Query<&mut Text, With<ImeInputText>>,
    mut span_q: Query<&mut TextSpan>,
) {
    rebuild_d2_code(
        &all_dirs,
        &all_vars,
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
    all_dirs: Query<&CanvasDirection>,
    all_vars: Query<&CanvasVars>,
    all_shapes: Query<&CanvasShape>,
    all_arrows: Query<&CanvasArrow>,
    mut state: ResMut<D2SourceState>,
    mut area_q: Query<&mut ImeInputBox, With<D2SourceCodeTextArea>>,
    mut text_q: Query<&mut Text, With<ImeInputText>>,
    mut span_q: Query<&mut TextSpan>,
) {
    rebuild_d2_code(
        &all_dirs,
        &all_vars,
        &all_shapes,
        &all_arrows,
        &mut state,
        &mut area_q,
        &mut text_q,
        &mut span_q,
    );
}

pub fn on_canvas_direction_inserted(
    _trigger: On<Insert<CanvasDirection>>,
    all_dirs: Query<&CanvasDirection>,
    all_vars: Query<&CanvasVars>,
    all_shapes: Query<&CanvasShape>,
    all_arrows: Query<&CanvasArrow>,
    mut state: ResMut<D2SourceState>,
    mut area_q: Query<&mut ImeInputBox, With<D2SourceCodeTextArea>>,
    mut text_q: Query<&mut Text, With<ImeInputText>>,
    mut span_q: Query<&mut TextSpan>,
) {
    rebuild_d2_code(
        &all_dirs,
        &all_vars,
        &all_shapes,
        &all_arrows,
        &mut state,
        &mut area_q,
        &mut text_q,
        &mut span_q,
    );
}

pub fn on_canvas_vars_inserted(
    _trigger: On<Insert<CanvasVars>>,
    all_dirs: Query<&CanvasDirection>,
    all_vars: Query<&CanvasVars>,
    all_shapes: Query<&CanvasShape>,
    all_arrows: Query<&CanvasArrow>,
    mut state: ResMut<D2SourceState>,
    mut area_q: Query<&mut ImeInputBox, With<D2SourceCodeTextArea>>,
    mut text_q: Query<&mut Text, With<ImeInputText>>,
    mut span_q: Query<&mut TextSpan>,
) {
    rebuild_d2_code(
        &all_dirs,
        &all_vars,
        &all_shapes,
        &all_arrows,
        &mut state,
        &mut area_q,
        &mut text_q,
        &mut span_q,
    );
}
