//! In-memory canvas data. No ECS entity handles or render assets survive a rebuild.
use super::{
    CanvasShape, CanvasVars, LayoutSettings,
    arrow::{ArrowDirection, ArrowStyle},
};
use bevy::prelude::Vec3;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CanvasDocument {
    pub shapes: Vec<ShapeData>,
    pub arrows: Vec<ArrowData>,
    pub layout: Option<LayoutSettings>,
    pub vars: Option<CanvasVars>,
    // Keep hand-written D2 intact even when the canvas represents only a subset.
    pub source: String,
    pub boards: super::action::boards::Boards,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShapeData {
    pub shape: CanvasShape,
    /// Canvas X/Y and stacking depth Z.
    pub position: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArrowData {
    pub(crate) inherited_step: bool,
    /// Ordered D2 IDs. Repeated IDs are valid for loops.
    pub shape_ids: Vec<String>,
    pub label: Option<String>,
    pub direction: ArrowDirection,
    pub style: ArrowStyle,
}

impl From<&super::CanvasArrow> for ArrowData {
    fn from(arrow: &super::CanvasArrow) -> Self {
        Self {
            inherited_step: false,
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
