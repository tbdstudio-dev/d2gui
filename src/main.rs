mod app;
mod canvas;
mod d2;
mod debug;
mod font;
mod ime_input;
mod ui;
mod windows;

use app::AppPlugin;
use bevy::{asset::AssetMetaCheck, prelude::*};
use canvas::CanvasPlugin;
use font::CjkFontPlugin;
use ime_input::ImeInputPlugin;
use ui::WorkspaceUiPlugin;
use vut::VutPlugin;

fn main() {
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins.set(AssetPlugin {
            meta_check: AssetMetaCheck::Never,
            ..default()
        }),
        VutPlugin,
        CjkFontPlugin,
        ImeInputPlugin,
        AppPlugin,
        CanvasPlugin,
        WorkspaceUiPlugin,
        d2::D2Plugin,
    ));

    #[cfg(debug_assertions)]
    app.add_plugins(debug::DebugLogPlugin);

    app.run();
}
