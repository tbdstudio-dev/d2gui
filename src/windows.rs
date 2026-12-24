pub mod about;
pub mod add_shape_modal;
pub mod arrow_editor_modal;
pub mod d2_source_code;
pub mod d2_svg;
pub mod import_d2_modal;
pub mod shape_editor_modal;
mod shape_picker;
pub mod toolbar;

pub use add_shape_modal::{AddShapeModalOverlay, AddShapeModalPlugin, spawn_add_shape_modal};
pub use arrow_editor_modal::ArrowEditorPlugin;
pub use d2_source_code::D2SourceCodePlugin;
pub use d2_svg::SvgImgPlugin;
pub use d2_svg::spawn_d2_svg_window;
pub use import_d2_modal::{
    ImportD2ModalOverlay, ImportD2ModalPlugin, ToggleImportD2Modal, spawn_import_d2_modal,
};
pub use shape_editor_modal::ShapeEditorPlugin;
pub use toolbar::ToolbarPlugin;

use bevy::ecs::system::SystemParam;
use bevy::ecs::world::EntityWorldMut;
use bevy::prelude::*;

fn spawn_icon_hint(parent: &mut ChildSpawnerCommands) {
    const URL: &str = "https://icons.d2lang.com/";
    let hint = (
        Text::new(format!("Browse SVG icons at {URL}")),
        TextFont {
            font_size: bevy::text::FontSize::Px(14.0),
            ..default()
        },
        TextColor(Color::srgb(0.48, 0.76, 1.0)),
    );
    #[cfg(target_arch = "wasm32")]
    parent
        .spawn(hint)
        .observe(|click: On<PointerClick>| open_link(click, URL));
    #[cfg(not(target_arch = "wasm32"))]
    parent.spawn(hint);
}

#[cfg(target_arch = "wasm32")]
fn open_link(mut click: On<PointerClick>, url: &str) {
    click.propagate(false);
    if click.button == PointerButton::Primary
        && let Some(window) = web_sys::window()
    {
        let _ = window.open_with_url_and_target_and_features(url, "_blank", "noopener,noreferrer");
    }
}

/// 掛載在任何「開啟時應該鎖定畫布互動」的彈出視窗根節點上
#[derive(Component, Default, Clone, Copy)]
pub struct BlockingModal;

/// 畫布系統專用的防誤觸守衛，自動偵測場上是否有任何 BlockingModal 開啟
#[derive(SystemParam)]
pub struct ActiveModalGuard<'w, 's> {
    modals: Query<'w, 's, (), With<BlockingModal>>,
}

impl ActiveModalGuard<'_, '_> {
    pub fn is_any_open(&self) -> bool {
        !self.modals.is_empty()
    }
}

pub fn safe_despawn(commands: &mut Commands, entity: Entity) {
    if let Ok(mut ec) = commands.get_entity(entity) {
        ec.queue_silenced(|entity: EntityWorldMut| {
            entity.despawn();
        });
    }
}
