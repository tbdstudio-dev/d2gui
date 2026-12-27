pub mod action;
pub mod arrow;
pub(crate) mod container;
pub mod d2_layout;
pub mod document;
pub(crate) mod grid;
pub mod import;
mod layout;
pub mod shape;
pub mod vars;

pub use arrow::{ArrowNode, CanvasArrow, OpenArrowEditorEvent};
pub use d2_layout::{D2Direction, D2Layout, LayoutSettings};

pub use import::spawn_initial_canvas;
pub use shape::{CanvasShape, OpenShapeEditorEvent, ShapeSpawnCounter, spawn_draggable_shape};
pub use vars::{CanvasVars, D2LayoutEngine, D2Var};

use arrow::{detect_arrow_click, setup_arrow_assets, update_and_draw_canvas_arrows};
use bevy::prelude::*;
use shape::{detect_shape_click, draw_selected_shape_highlight, setup_shape_assets};

#[derive(Resource, Default, PartialEq, Eq, Debug, Clone)]
pub enum CanvasToolMode {
    #[default]
    SelectAndDrag,
    ConnectArrow(Vec<Entity>),
    Delete,
}

pub struct CanvasPlugin;

impl Plugin for CanvasPlugin {
    fn build(&self, app: &mut App) {
        grid::install(app);
        app.add_plugins(action::ActionPlugin)
            .add_systems(Startup, layout::restore.after(spawn_initial_canvas))
            .add_systems(PostUpdate, shape::sync_board_colors)
            .add_systems(Last, layout::save)
            .init_resource::<ShapeSpawnCounter>()
            .init_resource::<CanvasToolMode>()
            .init_resource::<arrow::ArrowRoutes>()
            .init_resource::<arrow::CanvasHover>()
            .add_observer(on_canvas_cancel)
            .add_systems(
                Startup,
                (setup_arrow_assets, setup_shape_assets, spawn_initial_canvas).chain(),
            )
            .add_systems(
                Update,
                (
                    (
                        finish_tool,
                        arrow::route_arrows,
                        detect_arrow_click,
                        detect_shape_click,
                    )
                        .chain(),
                    update_and_draw_canvas_arrows.after(detect_arrow_click),
                    draw_selected_shape_highlight,
                ),
            );
    }
}

pub(crate) fn on_canvas_cancel(
    ev: On<crate::keyboard::Keyboard>,
    commands: Commands,
    mode: ResMut<CanvasToolMode>,
    shape_q: Query<&CanvasShape>,
    pickers: Query<Entity, With<arrow::DeletePicker>>,
) {
    if *ev.event() == crate::keyboard::Keyboard::Cancel {
        exit_tool_mode(commands, mode, shape_q, pickers);
    }
}

fn finish_tool(
    commands: Commands,
    mode: ResMut<CanvasToolMode>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    shape_q: Query<&CanvasShape>,
    pickers: Query<Entity, With<arrow::DeletePicker>>,
) {
    if !mouse_buttons.just_pressed(MouseButton::Right) {
        return;
    }
    exit_tool_mode(commands, mode, shape_q, pickers);
}

fn exit_tool_mode(
    mut commands: Commands,
    mut mode: ResMut<CanvasToolMode>,
    shape_q: Query<&CanvasShape>,
    pickers: Query<Entity, With<arrow::DeletePicker>>,
) {
    if *mode == CanvasToolMode::Delete {
        for entity in &pickers {
            commands.entity(entity).despawn();
        }
        *mode = CanvasToolMode::SelectAndDrag;
    } else if let CanvasToolMode::ConnectArrow(ref entities) = *mode {
        let nodes: Vec<ArrowNode> = entities
            .iter()
            .filter_map(|&entity| {
                shape_q.get(entity).ok().map(|shape| ArrowNode {
                    entity,
                    shape_id: shape.id.clone(),
                })
            })
            .collect();
        if nodes.len() >= 2 {
            commands.queue(action::CanvasAction::Connect(nodes));
        }
        *mode = CanvasToolMode::SelectAndDrag;
    }
}
