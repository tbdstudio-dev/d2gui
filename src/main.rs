mod app;
mod canvas;
mod debug;
mod font;
mod ime_input;
mod keyboard;
mod ui;
mod windows;

use app::AppPlugin;
use bevy::{asset::AssetMetaCheck, prelude::*};
use canvas::CanvasPlugin;
use font::CjkFontPlugin;
use ime_input::ImeInputPlugin;
use keyboard::KeyboardPlugin;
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
        KeyboardPlugin,
        AppPlugin,
        CanvasPlugin,
        WorkspaceUiPlugin,
    ));

    #[cfg(debug_assertions)]
    app.add_plugins(debug::DebugLogPlugin);

    app.run();
}

#[test]
fn default_plugins_include_the_window_event_loop() {
    // A render device alone can initialize without ever opening a window.
    assert!(DefaultPlugins.build().enabled::<bevy::winit::WinitPlugin>());
}
