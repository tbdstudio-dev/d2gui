//! In-memory canvas data. No ECS entity handles or render assets survive a rebuild.
use super::{
    CanvasDirection, CanvasShape, CanvasVars,
    arrow::{ArrowDirection, ArrowStyle},
};
use bevy::prelude::{Color, Vec3};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CanvasDocument {
    pub shapes: Vec<ShapeData>,
    pub arrows: Vec<ArrowData>,
    pub direction: Option<CanvasDirection>,
    pub vars: Option<CanvasVars>,
    // Keep hand-written D2 intact even when the canvas represents only a subset.
    pub source: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShapeData {
    pub shape: CanvasShape,
    /// Canvas X/Y and stacking depth Z.
    pub position: Vec3,
    pub header_color: Color,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArrowData {
    /// Ordered D2 IDs. Repeated IDs are valid for loops.
    pub shape_ids: Vec<String>,
    pub label: Option<String>,
    pub direction: ArrowDirection,
    pub style: ArrowStyle,
}

impl From<&super::CanvasArrow> for ArrowData {
    fn from(arrow: &super::CanvasArrow) -> Self {
        Self {
            shape_ids: arrow
                .nodes
                .iter()
                .map(|node| node.shape_id.clone())
                .collect(),
            label: arrow.label.clone(),
            direction: arrow.direction,
            style: arrow.style.clone(),
        }
    }
}
