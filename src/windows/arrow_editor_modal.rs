mod systems;
mod ui;

use bevy::prelude::*;

use crate::canvas::{CanvasArrow, CanvasDirection, CanvasShape, CanvasVars};
use crate::ime_input::ImeInputBox;
use crate::ui::dropdown::{DropdownPortal, close_all_dropdowns};
use crate::windows::d2_source_code::graph_to_code::build_d2_source_string;
use crate::windows::d2_source_code::{D2SourceCodeTextArea, D2SourceState};
use crate::windows::{BlockingModal, safe_despawn};

use systems::{
    block_enter_when_arrow_editor_open, enforce_single_line_arrow_label, scroll_arrow_editor_body,
    sync_arrow_editor_readouts, sync_editor_to_canvas_arrow,
};
use ui::on_open_arrow_editor;

#[derive(Component)]
#[require(BlockingModal)]
pub struct ArrowEditorWindow {
    pub arrow_entity: Entity,
    pub backup: CanvasArrow,
}

#[derive(Component, Clone, Copy)]
pub(super) enum ArrowEditorField {
    Label,
    StrokeToggle,
    StrokePicker,
    StrokeWidthSlider,
    AnimatedToggle,
}

#[derive(Component)]
pub(super) struct ArrowDirectionDropdownLabel;

#[derive(Component)]
pub(super) struct ArrowChainPreviewText;

#[derive(Component)]
pub(super) struct ArrowEditorScrollBody;

#[derive(Event)]
pub(super) struct SaveArrowEditorEvent;

#[derive(Event)]
pub(super) struct CancelArrowEditorEvent;

#[derive(Event)]
pub(super) struct DeleteArrowEditorEvent;

pub struct ArrowEditorPlugin;

impl Plugin for ArrowEditorPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_open_arrow_editor)
            .add_observer(on_save_arrow_editor)
            .add_observer(on_cancel_arrow_editor)
            .add_observer(on_delete_arrow_editor)
            .add_systems(PreUpdate, block_enter_when_arrow_editor_open)
            .add_systems(
                Update,
                (
                    scroll_arrow_editor_body,
                    sync_arrow_editor_readouts,
                    sync_editor_to_canvas_arrow,
                ),
            )
            .add_systems(PostUpdate, enforce_single_line_arrow_label);
    }
}

pub(super) fn format_chain_preview(arrow: &CanvasArrow) -> String {
    let sep = format!("  {}  ", arrow.direction.as_d2_str());
    arrow
        .nodes
        .iter()
        .map(|n| n.shape_id.as_str())
        .collect::<Vec<_>>()
        .join(&sep)
}

fn on_save_arrow_editor(
    _trigger: On<SaveArrowEditorEvent>,
    mut commands: Commands,
    ed_q: Query<Entity, With<ArrowEditorWindow>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    close_all_dropdowns(&mut portal_q, None);
    for win_ent in &ed_q {
        safe_despawn(&mut commands, win_ent);
    }
    commands.queue(sync_d2_code_in_world);
}

fn on_cancel_arrow_editor(
    _trigger: On<CancelArrowEditorEvent>,
    mut commands: Commands,
    ed_q: Query<(Entity, &ArrowEditorWindow)>,
    mut arrows: Query<&mut CanvasArrow>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    close_all_dropdowns(&mut portal_q, None);
    for (win_ent, ed) in &ed_q {
        if let Ok(mut arrow) = arrows.get_mut(ed.arrow_entity) {
            *arrow = ed.backup.clone();
        }
        safe_despawn(&mut commands, win_ent);
    }
    commands.queue(sync_d2_code_in_world);
}

fn on_delete_arrow_editor(
    _trigger: On<DeleteArrowEditorEvent>,
    mut commands: Commands,
    ed_q: Query<(Entity, &ArrowEditorWindow)>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    close_all_dropdowns(&mut portal_q, None);
    for (win_ent, ed) in &ed_q {
        safe_despawn(&mut commands, ed.arrow_entity);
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
