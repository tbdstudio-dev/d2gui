use bevy::prelude::*;

use crate::canvas::CanvasShape;
use crate::windows::d2_svg::{D2SvgViewportSlot, D2SvgWindow};

pub struct DebugLogPlugin;

impl Plugin for DebugLogPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                log_shape_size_changes,
                log_viewport_size_changes,
                log_subwindow_size,
            ),
        );
    }
}

fn log_shape_size_changes(query: Query<(Entity, &CanvasShape, &Sprite), Changed<Sprite>>) {
    for (entity, canvas_shape, sprite) in &query {
        if let Some(size) = sprite.custom_size {
            info!(
                "Shape {:?} ({}) -> h = {}, w = {}",
                entity, canvas_shape.label, size.y, size.x
            );
        }
    }
}

fn log_viewport_size_changes(
    query: Query<(Entity, &ComputedNode), (With<D2SvgViewportSlot>, Changed<ComputedNode>)>,
) {
    for (entity, computed) in &query {
        let size = computed.size();
        info!(
            "D2SvgViewport {:?} -> h = {}, w = {}",
            entity, size.y, size.x
        );
    }
}

fn log_subwindow_size(query: Query<&ComputedNode, (With<D2SvgWindow>, Changed<ComputedNode>)>) {
    for computed in &query {
        let logical_size = computed.size() * computed.inverse_scale_factor();
        info!(
            "2D SVG SubWindow -> 寬 w = {:.1}, 高 h = {:.1}",
            logical_size.x, logical_size.y
        );
    }
}
