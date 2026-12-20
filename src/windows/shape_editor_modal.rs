mod systems;
mod ui;

use bevy::prelude::*;

use crate::canvas::shape::ShapeTitleText;
use crate::canvas::{CanvasArrow, CanvasDirection, CanvasShape, CanvasVars, OpenShapeEditorEvent};
use crate::ime_input::ImeInputBox;
use crate::ui::dropdown::{DropdownPortal, close_all_dropdowns};
use crate::windows::d2_source_code::graph_to_code::build_d2_source_string;
use crate::windows::d2_source_code::{D2SourceCodeTextArea, D2SourceState};
use crate::windows::safe_despawn;

use systems::{scroll_shape_editor_body, sync_editor_to_canvas_shape, sync_shape_editor_readouts};
use ui::on_open_shape_editor;

pub(super) const SHAPE_KINDS: &[&str] = &[
    "rectangle",
    "square",
    "circle",
    "oval",
    "diamond",
    "hexagon",
    "cylinder",
    "queue",
    "package",
    "step",
    "callout",
    "stored_data",
    "person",
    "cloud",
    "page",
    "document",
    "image",
    "class",
    "sql_table",
];

#[derive(Component)]
pub struct ShapeEditorWindow {
    pub shape_entity: Entity,
    pub backup: CanvasShape,
}

#[derive(Component, Clone, Copy)]
pub(super) enum EditorField {
    Label,
    Icon,
    FillToggle,
    FillPicker,
    StrokeToggle,
    StrokePicker,
    StrokeWidthSlider,
    StrokeDashSlider,
    RadiusSlider,
    ShadowToggle,
    ThreeDToggle,
}

#[derive(Component)]
pub(super) struct ShapeKindDropdownLabel;

#[derive(Component)]
pub(super) struct ShapeEditorScrollBody;

#[derive(Component)]
pub(super) struct ShapeEditorErrorText;

#[derive(Event)]
pub(super) struct SaveShapeEditorEvent;

#[derive(Event)]
pub(super) struct CancelShapeEditorEvent;

pub struct ShapeEditorPlugin;

impl Plugin for ShapeEditorPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_open_shape_editor)
            .add_observer(on_save_shape_editor)
            .add_observer(on_cancel_shape_editor)
            .add_observer(on_delete_shape_editor)
            .add_systems(
                Update,
                (
                    scroll_shape_editor_body,
                    sync_shape_editor_readouts,
                    sync_editor_to_canvas_shape,
                ),
            );
    }
}

// 1. 在 CancelShapeEditorEvent 下方新增事件
#[derive(Event)]
pub(super) struct DeleteShapeEditorEvent;

// 3. 在 on_cancel_shape_editor 下方新增處理函式
fn on_delete_shape_editor(
    _trigger: On<DeleteShapeEditorEvent>,
    mut commands: Commands,
    ed_q: Query<(Entity, &ShapeEditorWindow)>,
    mut arrows: Query<(
        Entity,
        &mut CanvasArrow,
        Option<&crate::canvas::arrow::ArrowHeadVisual>,
        Option<&crate::canvas::arrow::ArrowLabelVisual>,
        Option<&crate::canvas::arrow::ArrowLineVisual>,
    )>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    close_all_dropdowns(&mut portal_q, None);

    for (win_ent, ed) in &ed_q {
        let target_shape = ed.shape_entity;

        // 清理所有連接到此 Shape 的箭頭
        for (arrow_ent, mut arrow, heads, lbl, lines) in &mut arrows {
            let had_target = arrow.nodes.iter().any(|n| n.entity == target_shape);
            if !had_target {
                continue;
            }
            arrow.nodes.retain(|n| n.entity != target_shape);
            if arrow.nodes.len() < 2 {
                if let Some(h) = heads {
                    for &he in &h.0 {
                        safe_despawn(&mut commands, he);
                    }
                }
                if let Some(l) = lbl {
                    safe_despawn(&mut commands, l.0);
                }
                if let Some(ln) = lines {
                    for &le in &ln.0 {
                        safe_despawn(&mut commands, le);
                    }
                }
                safe_despawn(&mut commands, arrow_ent);
            }
        }

        // 銷毀 Shape 本體（連同子節點文字與外框）及編輯視窗
        safe_despawn(&mut commands, target_shape);
        safe_despawn(&mut commands, win_ent);
    }

    commands.queue(sync_d2_code_in_world);
}

pub(super) fn validate_shape_for_save(shape: &CanvasShape) -> Result<(), &'static str> {
    if shape.kind == "image" {
        let Some(url) = shape
            .icon
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return Err("Shape type 'image' requires an SVG URL in Icon URL.");
        };
        let path_part = url.split(['?', '#']).next().unwrap_or(url);
        if !path_part.to_ascii_lowercase().ends_with(".svg") {
            return Err("Icon URL must end with .svg when shape type is 'image'.");
        }
    }
    Ok(())
}

fn on_save_shape_editor(
    _trigger: On<SaveShapeEditorEvent>,
    mut commands: Commands,
    ed_q: Query<(Entity, &ShapeEditorWindow)>,
    shapes: Query<&CanvasShape>,
    mut node_queries: ParamSet<(
        Query<(&mut Text, &mut Node), With<ShapeEditorErrorText>>,
        Query<(&mut Node, &DropdownPortal)>,
    )>,
) {
    let Ok((win_ent, ed)) = ed_q.single() else {
        return;
    };

    if let Ok(shape) = shapes.get(ed.shape_entity) {
        if let Err(msg) = validate_shape_for_save(shape) {
            if let Ok((mut txt, mut node)) = node_queries.p0().single_mut() {
                txt.0 = msg.to_string();
                node.display = Display::Flex;
            }
            return;
        }
    }

    close_all_dropdowns(&mut node_queries.p1(), None);
    safe_despawn(&mut commands, win_ent);
}

fn on_cancel_shape_editor(
    _trigger: On<CancelShapeEditorEvent>,
    mut commands: Commands,
    ed_q: Query<(Entity, &ShapeEditorWindow)>,
    mut shapes: Query<(&mut CanvasShape, &Children)>,
    mut title_q: Query<&mut Text2d, With<ShapeTitleText>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    close_all_dropdowns(&mut portal_q, None);
    for (win_ent, ed) in &ed_q {
        if let Ok((mut shape, children)) = shapes.get_mut(ed.shape_entity) {
            *shape = ed.backup.clone();
            for &child in children {
                if let Ok(mut t2d) = title_q.get_mut(child) {
                    t2d.0 = shape.label.clone();
                }
            }
        }
        safe_despawn(&mut commands, win_ent);
    }
    commands.queue(sync_d2_code_in_world);
}

pub(super) fn sync_d2_code_in_world(world: &mut World) {
    let new_code = {
        let mut dirs_q = world.query::<&CanvasDirection>();
        let mut vars_q = world.query::<&CanvasVars>();
        let mut shapes_q = world.query::<&CanvasShape>();
        let mut arrows_q = world.query::<&CanvasArrow>();
        build_d2_source_string(
            &dirs_q.query(world),
            &vars_q.query(world),
            &shapes_q.query(world),
            &arrows_q.query(world),
        )
    };

    if let Some(mut state) = world.get_resource_mut::<D2SourceState>() {
        if state.code == new_code {
            return;
        }
        state.code = new_code.clone();
    }

    let mut text_updates = Vec::new();
    let mut area_q = world.query_filtered::<&mut ImeInputBox, With<D2SourceCodeTextArea>>();
    for mut area in area_q.iter_mut(world) {
        area.value = new_code.clone();
        text_updates.push(area.text_entity);
    }
    for text_ent in text_updates {
        if let Some(mut txt) = world.get_mut::<Text>(text_ent) {
            txt.0 = new_code.clone();
        }
    }
}
