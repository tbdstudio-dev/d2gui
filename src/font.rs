use bevy::asset::LoadState;
use bevy::prelude::*;
use bevy::text::FontSource;

pub struct CjkFontPlugin;

impl Plugin for CjkFontPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_cjk_font)
            .add_systems(Update, ensure_cjk_font);
    }
}

#[derive(Resource)]
pub struct CjkFontState {
    pub handle: Handle<Font>,
    pub loaded: bool,
}

fn load_cjk_font(mut commands: Commands, asset_server: Res<AssetServer>) {
    let handle: Handle<Font> = asset_server.load("font.ttf");
    commands.insert_resource(CjkFontState {
        handle,
        loaded: false,
    });
}

fn ensure_cjk_font(
    asset_server: Res<AssetServer>,
    mut font_state: ResMut<CjkFontState>,
    mut texts: Query<&mut TextFont>,
) {
    if !font_state.loaded {
        match asset_server.get_load_state(&font_state.handle) {
            Some(LoadState::Loaded) => font_state.loaded = true,
            Some(LoadState::Failed(err)) => {
                font_state.loaded = true;
                warn!("font.ttf 載入失敗：{:?}", err);
                return;
            }
            _ => return,
        }
    }

    let target_font: FontSource = font_state.handle.clone().into();
    for mut tf in &mut texts {
        if tf.font != target_font {
            tf.font = target_font.clone();
        }
    }
}
