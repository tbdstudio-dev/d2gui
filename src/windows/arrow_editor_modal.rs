use crate::ui::color::{self, Paint};
mod systems;
mod ui;

use bevy::prelude::*;

use crate::canvas::CanvasArrow;
use crate::canvas::action::CanvasAction;
use crate::ui::dropdown::{DropdownPortal, close_all_dropdowns};
use crate::windows::{BlockingModal, safe_despawn};

use systems::{
    enforce_single_line_arrow_label, scroll_arrow_editor_body, sync_editor_to_canvas_arrow,
};
use ui::on_open_arrow_editor;

#[derive(Component)]
#[require(BlockingModal)]
pub struct ArrowEditorWindow {
    pub arrow_entity: Entity,
}

#[derive(Component, Clone, Copy)]
pub(super) enum ArrowEditorField {
    Label,
    StrokeWidthSlider,
    AnimatedToggle,
}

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
            .add_observer(ui::choose_arrow)
            .add_observer(on_save_arrow_editor)
            .add_observer(on_cancel_arrow_editor)
            .add_observer(on_delete_arrow_editor)
            .add_observer(
                |ev: On<crate::keyboard::Keyboard>,
                 modal: Query<(), With<ArrowEditorWindow>>,
                 mut commands: Commands| {
                    if modal.is_empty() {
                        return;
                    }
                    match *ev.event() {
                        crate::keyboard::Keyboard::Cancel => {
                            commands.trigger(CancelArrowEditorEvent)
                        }
                        crate::keyboard::Keyboard::Confirm => {
                            commands.trigger(SaveArrowEditorEvent)
                        }
                        _ => {}
                    }
                },
            )
            .add_systems(
                Update,
                (
                    scroll_arrow_editor_body,
                    sync_editor_to_canvas_arrow,
                    ui::style_directions,
                ),
            )
            .add_systems(PostUpdate, enforce_single_line_arrow_label);
    }
}

fn direction_symbol(direction: crate::canvas::arrow::ArrowDirection) -> &'static str {
    use crate::canvas::arrow::ArrowDirection::*;
    match direction {
        Line => "—",
        Forward => "→",
        Backward => "←",
        Bidirectional => "↔",
    }
}

pub(super) fn format_chain_preview(arrow: &CanvasArrow) -> String {
    let sep = format!("  {}  ", direction_symbol(arrow.direction));
    arrow
        .nodes
        .iter()
        .map(|n| n.shape_id.as_str())
        .collect::<Vec<_>>()
        .join(&sep)
}

fn on_save_arrow_editor(
    _trigger: On<SaveArrowEditorEvent>,
    colors: color::Fields,
    mut commands: Commands,
    ed_q: Query<Entity, With<ArrowEditorWindow>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    if color::read(&colors, Paint::Stroke).is_err() {
        return;
    }
    close_all_dropdowns(&mut portal_q, None);
    for win_ent in &ed_q {
        commands.queue(CanvasAction::Save);
        safe_despawn(&mut commands, win_ent);
    }
}

fn on_cancel_arrow_editor(
    _trigger: On<CancelArrowEditorEvent>,
    mut commands: Commands,
    ed_q: Query<Entity, With<ArrowEditorWindow>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    close_all_dropdowns(&mut portal_q, None);
    for win_ent in &ed_q {
        commands.queue(CanvasAction::Cancel);
        safe_despawn(&mut commands, win_ent);
    }
}

fn on_delete_arrow_editor(
    _trigger: On<DeleteArrowEditorEvent>,
    mut commands: Commands,
    ed_q: Query<(Entity, &ArrowEditorWindow)>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    close_all_dropdowns(&mut portal_q, None);
    for (win_ent, ed) in &ed_q {
        commands.queue(CanvasAction::DeleteArrow(ed.arrow_entity));
        safe_despawn(&mut commands, win_ent);
    }
}
