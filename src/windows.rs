pub mod add_shape_modal;
pub mod arrow_editor_modal;
pub mod d2_source_code;
pub mod d2_svg;
pub mod shape_editor_modal;
pub mod toolbar;

pub use add_shape_modal::AddShapeModalPlugin;
pub use add_shape_modal::{AddShapeModalOverlay, spawn_add_shape_modal};
pub use arrow_editor_modal::ArrowEditorPlugin;
pub use d2_source_code::D2SourceCodePlugin;
pub use d2_svg::SvgImgPlugin;
pub use d2_svg::spawn_d2_svg_window;
pub use shape_editor_modal::ShapeEditorPlugin;
pub use toolbar::ToolbarPlugin;

use bevy::ecs::world::EntityWorldMut;
use bevy::prelude::*;

pub fn safe_despawn(commands: &mut Commands, entity: Entity) {
    if let Ok(mut ec) = commands.get_entity(entity) {
        ec.queue_silenced(|entity: EntityWorldMut| {
            entity.despawn();
        });
    }
}
