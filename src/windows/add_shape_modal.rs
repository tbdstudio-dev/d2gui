mod systems;
mod ui;

pub use ui::spawn_add_shape_modal;

use std::collections::HashSet;
use std::sync::atomic::{AtomicU32, Ordering};

use bevy::prelude::*;

pub(super) use crate::canvas::shape::SHAPE_KINDS;
use crate::canvas::{CanvasShape, DEFAULT_SHAPE_SIZE};
use crate::windows::BlockingModal;

#[derive(Component)]
#[require(BlockingModal)]
pub struct AddShapeModalOverlay;

#[derive(Component)]
pub struct AddShapeModalWindow;

#[derive(Component)]
pub(super) struct AddShapeNameInput;

#[derive(Component)]
pub(super) struct AddShapeIdInput;

#[derive(Component)]
pub(super) struct AddShapeIconSection;

#[derive(Component)]
pub(super) struct AddShapeIconInput;

#[derive(Component)]
pub(super) struct ShapeKindDropdownLabel;

#[derive(Component)]
pub(super) struct AddShapeErrorText;

#[derive(Event)]
pub(super) struct CancelAddShapeEvent;

#[derive(Event)]
pub(super) struct ConfirmAddShapeEvent;

#[derive(Resource, Clone, Debug)]
pub struct AddShapeDraft {
    pub shape_kind_index: usize,
    pub default_size: Vec2,
    pub color_index: usize,
}

impl Default for AddShapeDraft {
    fn default() -> Self {
        Self {
            shape_kind_index: 0,
            default_size: DEFAULT_SHAPE_SIZE,
            color_index: 0,
        }
    }
}

pub struct AddShapeModalPlugin;

impl Plugin for AddShapeModalPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(systems::on_cancel_modal)
            .add_observer(systems::on_create_shape);
    }
}

static SHAPE_ID_NONCE: AtomicU32 = AtomicU32::new(0x9E37_79B9);

pub fn generate_random_shape_id(existing: &Query<&CanvasShape>) -> String {
    let used: HashSet<&str> = existing.iter().map(|s| s.id.as_str()).collect();

    let nonce = SHAPE_ID_NONCE.fetch_add(0x85EB_CA6B, Ordering::Relaxed);
    let stack_addr = (&used as *const _ as usize) as u32;
    let mut seed =
        nonce ^ stack_addr.rotate_left(13) ^ (used.len() as u32).wrapping_mul(0xC2B2_AE35);
    if seed == 0 {
        seed = 0x1234_5678;
    }

    loop {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let candidate = format!("shape_{:04x}", seed & 0xFFFF);
        if !used.contains(candidate.as_str()) {
            return candidate;
        }
    }
}
