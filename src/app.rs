use bevy::prelude::*;
use vut::SelectThemeId;

#[derive(Resource)]
pub struct MainCamera(pub Entity);

pub struct AppPlugin;

impl Plugin for AppPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, setup_core);
    }
}

pub fn setup_core(mut commands: Commands, mut theme_select: MessageWriter<SelectThemeId>) {
    theme_select.write(SelectThemeId(String::from("frosted_dark")));
    commands.insert_resource(ClearColor(Color::srgb(0.11, 0.12, 0.14)));

    let camera = commands.spawn(Camera2d).id();
    commands.insert_resource(MainCamera(camera));
}
