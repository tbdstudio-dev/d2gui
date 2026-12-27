use bevy::prelude::*;

use super::D2SvgViewportSlot;
use super::svg_img::IconFetchChannel;

use crate::windows::d2_source_code::D2SourceState;

#[cfg(target_arch = "wasm32")]
use crate::windows::d2_svg::rebuild_d2_svg_stage;

#[cfg(target_arch = "wasm32")]
mod d2_bridge {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = requestRenderD2)]
        pub fn request_render_d2(code: &str, animate_interval: u32);

        #[wasm_bindgen(js_name = getD2RenderVersion)]
        pub fn get_d2_render_version() -> u32;

        #[wasm_bindgen(js_name = readD2Error)]
        pub fn read_error() -> String;

        #[wasm_bindgen(js_name = readLatestD2Svg)]
        pub fn read_latest_d2_svg() -> String;
        #[wasm_bindgen(js_name = readD2Preview)]
        pub fn read_preview() -> String;
        #[wasm_bindgen(js_name = readD2Overlay)]
        pub fn read_overlay() -> String;
    }
}

pub struct D2Plugin;

impl Plugin for D2Plugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (trigger_d2_compile_on_edit, poll_d2_svg_result));
    }
}

fn trigger_d2_compile_on_edit(source: Res<D2SourceState>) {
    if !source.is_changed() {
        return;
    }
    // D2 needs the entire board tree and root config for animated SVGs.
    #[cfg(target_arch = "wasm32")]
    d2_bridge::request_render_d2(
        &source.code,
        crate::canvas::import::animation_interval(&source.code),
    );
}

/// 2. 輪詢 JS 編譯版本號：只要 JS 算完新版 SVG，就重繪 2D SVG 視窗
fn poll_d2_svg_result(
    mut last_version: Local<u32>,
    mut commands: Commands,
    mut slot_q: Query<(Entity, &mut D2SvgViewportSlot, &Node)>,
    children_q: Query<&Children>,
    icon_channel: Res<IconFetchChannel>,
    #[cfg(target_arch = "wasm32")] mut download: Query<
        &mut Visibility,
        With<super::SvgDownloadButton>,
    >,
) {
    #[cfg(target_arch = "wasm32")]
    {
        let current_ver = d2_bridge::get_d2_render_version();
        let Ok((stage_entity, mut slot, slot_node)) = slot_q.single_mut() else {
            return;
        };
        // A reopened preview needs the current SVG even if the source has not changed.
        if current_ver == 0 || (current_ver == *last_version && !slot.is_added()) {
            return;
        }
        *last_version = current_ver;

        let error = d2_bridge::read_error();
        let original = d2_bridge::read_latest_d2_svg();
        let result = if error.is_empty() {
            rebuild_d2_svg_stage(
                &mut commands,
                stage_entity,
                &mut slot,
                slot_node,
                &children_q,
                &icon_channel,
                &original,
                &d2_bridge::read_preview(),
                d2_bridge::read_overlay(),
            )
        } else {
            Err(error)
        };
        for mut visibility in &mut download {
            *visibility = if !original.is_empty() {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
        if let Err(error) = result {
            // The browser may still display D2's SVG when VUT cannot parse it.
            slot.latest_svg = original;
            commands
                .entity(stage_entity)
                .despawn_children()
                .with_children(|stage| {
                    stage.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(16.),
                            right: Val::Px(16.),
                            top: Val::Px(16.),
                            ..default()
                        },
                        Text::new(preview_error(&error)),
                        TextLayout::linebreak(bevy::text::LineBreak::WordOrCharacter),
                        TextFont {
                            font_size: bevy::text::FontSize::Px(15.),
                            ..default()
                        },
                        TextColor(Color::srgb(0.62, 0.13, 0.10)),
                        Pickable::IGNORE,
                    ));
                });
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (
            &mut last_version,
            &mut commands,
            &mut slot_q,
            &children_q,
            &icon_channel,
        );
    }
}

#[cfg(any(target_arch = "wasm32", test))]
fn preview_error(error: &str) -> String {
    let hint = if error.contains("edge from grid") && error.contains("cannot enter itself") {
        "Grid cells cannot connect directly to their own children. Switch to Hierarchical or wrap the parent in another container.\n\n"
    } else {
        ""
    };
    format!("D2 preview unavailable\n\n{hint}{error}")
}

#[test]
fn grid_error_keeps_source_locations() {
    let error = "index:8:26: edge from grid cell a cannot enter itself";
    let message = preview_error(error);
    assert!(message.contains("Hierarchical") && message.contains(error));
    assert!(!preview_error("index:1:2: syntax error").contains("Hierarchical"));
}
