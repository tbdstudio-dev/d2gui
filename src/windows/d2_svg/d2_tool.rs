use bevy::prelude::*;

use super::D2SvgViewportSlot;
use super::svg_img::IconFetchChannel;
use crate::ime_input::ImeInputBox;
use crate::windows::d2_source_code::D2SourceCodeTextArea;

#[cfg(target_arch = "wasm32")]
use crate::windows::d2_svg::rebuild_d2_svg_stage;

#[cfg(target_arch = "wasm32")]
mod d2_bridge {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = requestRenderD2)]
        pub fn request_render_d2(code: &str);

        #[wasm_bindgen(js_name = getD2RenderVersion)]
        pub fn get_d2_render_version() -> u32;

        #[wasm_bindgen(js_name = readLatestD2Svg)]
        pub fn read_latest_d2_svg() -> String;
    }
}

pub struct D2Plugin;

impl Plugin for D2Plugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (trigger_d2_compile_on_edit, poll_d2_svg_result));
    }
}

/// 1. 直接比對字串內容（不依賴 Changed<ImeInputBox>），只有文字真正變動時才呼叫一次 requestRenderD2
fn trigger_d2_compile_on_edit(
    mut last_compiled_code: Local<String>,
    area_q: Query<&ImeInputBox, With<D2SourceCodeTextArea>>,
) {
    let Ok(input_box) = area_q.single() else {
        return;
    };

    // 字串沒變（包含只按方向鍵移動游標、或閒置時）直接跳過，絕不重置 JS 的 250ms 防抖動！
    if input_box.value == *last_compiled_code {
        return;
    }
    *last_compiled_code = input_box.value.clone();

    #[cfg(target_arch = "wasm32")]
    d2_bridge::request_render_d2(&input_box.value);
}

/// 2. 輪詢 JS 編譯版本號：只要 JS 算完新版 SVG，就重繪 2D SVG 視窗
fn poll_d2_svg_result(
    mut last_version: Local<u32>,
    mut commands: Commands,
    mut slot_q: Query<(Entity, &mut D2SvgViewportSlot, &Node)>,
    children_q: Query<&Children>,
    icon_channel: Res<IconFetchChannel>, // <-- 1. 加上這個參數
) {
    #[cfg(target_arch = "wasm32")]
    {
        let current_ver = d2_bridge::get_d2_render_version();
        if current_ver == 0 || current_ver == *last_version {
            return;
        }
        *last_version = current_ver;

        let new_svg = d2_bridge::read_latest_d2_svg();
        if new_svg.is_empty() {
            return;
        }

        if let Ok((stage_entity, mut slot, slot_node)) = slot_q.single_mut() {
            rebuild_d2_svg_stage(
                &mut commands,
                stage_entity,
                &mut slot,
                slot_node,
                &children_q,
                &icon_channel, // <-- 2. 傳入第 6 個參數
                &new_svg,
            );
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
