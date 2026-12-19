use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use vut::SubWindowClosed;

use super::{
    AnimatedCheckboxBtn, ArrowEditorWindow, ArrowLabelInput, DirectionOptionBtn,
    StrokeColorOptionBtn, StrokeWidthOptionBtn,
};
use crate::canvas::arrow::{ArrowHeadVisual, ArrowLabelVisual};
use crate::canvas::{CanvasArrow, CanvasDirection, CanvasShape, CanvasVars};
use crate::ime_input::{ImeInputBox, ImeInputText};
use crate::windows::d2_source_code::graph_to_code::rebuild_d2_code;
use crate::windows::d2_source_code::{D2SourceCodeTextArea, D2SourceState};
use crate::windows::safe_despawn;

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
    mut q: Query<(Entity, &mut ImeInputBox), With<ArrowLabelInput>>,
    children_q: Query<&Children>,
    mut text_q: Query<&mut Text>,
    mut span_q: Query<&mut TextSpan>,
) {
    for (root_ent, mut box_val) in &mut q {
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

pub(super) fn on_subwindow_closed_arrow(
    mut reader: MessageReader<SubWindowClosed>,
    mut commands: Commands,
    q: Query<Entity, With<ArrowEditorWindow>>,
) {
    for msg in reader.read() {
        if q.contains(msg.window) {
            safe_despawn(&mut commands, msg.window);
        }
    }
}

pub(super) fn cleanup_hidden_arrow_window(
    mut commands: Commands,
    q: Query<(Entity, &Node, &InheritedVisibility), With<ArrowEditorWindow>>,
) {
    for (e, node, vis) in &q {
        if node.display == Display::None || !vis.get() {
            safe_despawn(&mut commands, e);
        }
    }
}

pub(super) fn on_select_direction(
    mut click: On<PointerClick>,
    btn_q: Query<&DirectionOptionBtn>,
    mut win_q: Query<&mut ArrowEditorWindow>,
) {
    click.propagate(false);
    let Ok(btn) = btn_q.get(click.entity) else {
        return;
    };
    if let Ok(mut win) = win_q.single_mut() {
        win.draft_direction = btn.0;
    }
}

pub(super) fn on_toggle_animated(
    mut click: On<PointerClick>,
    mut win_q: Query<&mut ArrowEditorWindow>,
) {
    click.propagate(false);
    if let Ok(mut win) = win_q.single_mut() {
        win.draft_style.animated = !win.draft_style.animated;
    }
}

pub(super) fn on_select_stroke_color(
    mut click: On<PointerClick>,
    btn_q: Query<&StrokeColorOptionBtn>,
    mut win_q: Query<&mut ArrowEditorWindow>,
) {
    click.propagate(false);
    let Ok(btn) = btn_q.get(click.entity) else {
        return;
    };
    if let Ok(mut win) = win_q.single_mut() {
        win.draft_style.stroke = btn.0.clone();
    }
}

pub(super) fn on_select_stroke_width(
    mut click: On<PointerClick>,
    btn_q: Query<&StrokeWidthOptionBtn>,
    mut win_q: Query<&mut ArrowEditorWindow>,
) {
    click.propagate(false);
    let Ok(btn) = btn_q.get(click.entity) else {
        return;
    };
    if let Ok(mut win) = win_q.single_mut() {
        win.draft_style.stroke_width = btn.0;
    }
}

pub(super) fn on_cancel_editor(
    _click: On<PointerClick>,
    mut commands: Commands,
    win_q: Query<Entity, With<ArrowEditorWindow>>,
) {
    for e in &win_q {
        safe_despawn(&mut commands, e);
    }
}

pub(super) fn on_save_arrow(
    _click: On<PointerClick>,
    mut commands: Commands,
    win_q: Query<(Entity, &ArrowEditorWindow)>,
    mut inputs: ParamSet<(
        Query<&ImeInputBox, With<ArrowLabelInput>>,
        Query<&mut ImeInputBox, With<D2SourceCodeTextArea>>,
    )>,
    mut arrows: ParamSet<(Query<&mut CanvasArrow>, Query<&CanvasArrow>)>,
    all_dirs: Query<&CanvasDirection>,
    all_vars: Query<&CanvasVars>,
    all_shapes: Query<&CanvasShape>,
    mut state: ResMut<D2SourceState>,
    mut text_q: Query<&mut Text, With<ImeInputText>>,
    mut span_q: Query<&mut TextSpan>,
) {
    let Ok((win_ent, editor)) = win_q.single() else {
        return;
    };
    let trimmed = inputs
        .p0()
        .single()
        .map(|b| b.value.replace(['\n', '\r'], "").trim().to_string())
        .ok();
    if let (Some(val), Ok(mut arrow)) = (trimmed, arrows.p0().get_mut(editor.arrow_entity)) {
        arrow.label = if val.is_empty() { None } else { Some(val) };
        arrow.direction = editor.draft_direction;
        arrow.style = editor.draft_style.clone();
    }
    safe_despawn(&mut commands, win_ent);
    rebuild_d2_code(
        &all_dirs,
        &all_vars,
        &all_shapes,
        &arrows.p1(),
        &mut state,
        &mut inputs.p1(),
        &mut text_q,
        &mut span_q,
    );
}

pub(super) fn on_delete_arrow(
    _click: On<PointerClick>,
    mut commands: Commands,
    win_q: Query<(Entity, &ArrowEditorWindow)>,
    head_q: Query<&ArrowHeadVisual>,
    lbl_q: Query<&ArrowLabelVisual>,
    mut arrows: ParamSet<(Query<&mut CanvasArrow>, Query<&CanvasArrow>)>,
    all_dirs: Query<&CanvasDirection>,
    all_vars: Query<&CanvasVars>,
    all_shapes: Query<&CanvasShape>,
    mut state: ResMut<D2SourceState>,
    mut area_q: Query<&mut ImeInputBox, With<D2SourceCodeTextArea>>,
    mut text_q: Query<&mut Text, With<ImeInputText>>,
    mut span_q: Query<&mut TextSpan>,
) {
    let Ok((win_ent, editor)) = win_q.single() else {
        return;
    };
    if let Ok(heads) = head_q.get(editor.arrow_entity) {
        for &h in &heads.0 {
            safe_despawn(&mut commands, h);
        }
    }
    if let Ok(lbl) = lbl_q.get(editor.arrow_entity) {
        safe_despawn(&mut commands, lbl.0);
    }
    if let Ok(mut arrow) = arrows.p0().get_mut(editor.arrow_entity) {
        arrow.nodes.clear();
    }
    safe_despawn(&mut commands, editor.arrow_entity);
    safe_despawn(&mut commands, win_ent);
    rebuild_d2_code(
        &all_dirs,
        &all_vars,
        &all_shapes,
        &arrows.p1(),
        &mut state,
        &mut area_q,
        &mut text_q,
        &mut span_q,
    );
}
