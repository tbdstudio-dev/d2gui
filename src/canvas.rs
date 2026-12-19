pub mod arrow;
pub mod direction;
pub mod import;
pub mod shape;
pub mod vars;

pub use arrow::{ArrowNode, CanvasArrow, OpenArrowEditorEvent};
pub use direction::{CanvasDirection, D2Direction};

pub use import::{import_d2_code_to_canvas, spawn_initial_canvas};
pub use shape::{
    CanvasShape, DEFAULT_SHAPE_SIZE, OpenShapeEditorEvent, ShapeAssets, ShapeSpawnCounter,
    spawn_draggable_shape,
};
pub use vars::{CanvasVars, D2LayoutEngine, D2Var};

use arrow::{
    ArrowHeadAssets, detect_arrow_click, setup_arrow_assets, spawn_canvas_arrow,
    update_and_draw_canvas_arrows,
};
use bevy::prelude::*;
use shape::{detect_shape_click, draw_selected_shape_highlight, setup_shape_assets};

#[derive(Resource, Default, PartialEq, Eq, Debug, Clone)]
pub enum CanvasToolMode {
    #[default]
    SelectAndDrag,
    ConnectArrow(Vec<Entity>),
}

pub struct CanvasPlugin;

impl Plugin for CanvasPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShapeSpawnCounter>()
            .init_resource::<CanvasToolMode>()
            .add_systems(
                Startup,
                (setup_arrow_assets, setup_shape_assets, spawn_initial_canvas).chain(),
            )
            .add_systems(
                Update,
                (
                    detect_shape_click,
                    detect_arrow_click,
                    finish_arrow_chain_on_esc_or_right_click,
                    update_and_draw_canvas_arrows,
                    draw_selected_shape_highlight,
                ),
            );
    }
}

fn finish_arrow_chain_on_esc_or_right_click(
    mut commands: Commands,
    mut mode: ResMut<CanvasToolMode>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    shape_q: Query<&CanvasShape>,
    arrow_assets: Res<ArrowHeadAssets>,
) {
    let CanvasToolMode::ConnectArrow(ref entities) = *mode else {
        return;
    };
    if keys.just_pressed(KeyCode::Escape) || mouse_buttons.just_pressed(MouseButton::Right) {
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
            spawn_canvas_arrow(&mut commands, &arrow_assets, nodes, None);
        }
        *mode = CanvasToolMode::SelectAndDrag;
    }
}
