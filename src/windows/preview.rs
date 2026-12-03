use super::{EditorState, EditorWindow};
use eframe::egui;
use std::sync::{Arc, Mutex};

enum RenderResult {
    Idle,
    Loading,
    Success(String),
    Error(String),
}

pub struct PreviewWindow {
    last_rendered_code: String,
    result: Arc<Mutex<RenderResult>>,
    needs_dom_update: Arc<Mutex<bool>>,
    last_valid_svg: Option<String>,
}

impl Default for PreviewWindow {
    fn default() -> Self {
        Self {
            last_rendered_code: String::new(),
            result: Arc::new(Mutex::new(RenderResult::Idle)),
            needs_dom_update: Arc::new(Mutex::new(false)),
            last_valid_svg: None,
        }
    }
}

// 綁定 index.html 裡的兩個全域 JS 函式
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_name = renderD2Svg)]
    async fn render_d2_svg_js(code: &str) -> Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>;

    #[wasm_bindgen(js_name = syncSvgOverlay)]
    fn sync_svg_overlay_js(
        svg_content: Option<&str>,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        visible: bool,
    );
    #[wasm_bindgen(js_name = downloadSvg)]
    fn download_svg_js(filename: &str, svg_content: &str);
}

impl PreviewWindow {
    fn trigger_render(&mut self, ctx: &egui::Context, code: &str) {
        self.last_rendered_code = code.to_owned();

        if let Ok(mut res) = self.result.lock() {
            *res = RenderResult::Loading;
        }

        let result_clone = Arc::clone(&self.result);
        let dom_flag = Arc::clone(&self.needs_dom_update);
        let ctx_clone = ctx.clone();
        let code_owned = code.to_owned();

        // 1. 網頁版：呼叫 index.html 載入的官方 @terrastruct/d2
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            match render_d2_svg_js(&code_owned).await {
                Ok(val) => {
                    if let Some(svg_str) = val.as_string() {
                        if let Ok(mut res) = result_clone.lock() {
                            *res = RenderResult::Success(svg_str);
                        }
                        if let Ok(mut flag) = dom_flag.lock() {
                            *flag = true;
                        }
                    }
                }
                Err(err) => {
                    let msg = err.as_string().unwrap_or_else(|| format!("{err:?}"));
                    if let Ok(mut res) = result_clone.lock() {
                        *res = RenderResult::Error(format!("D2 編譯錯誤:\n{msg}"));
                    }
                }
            }
            ctx_clone.request_repaint();
        });

        // 2. 桌面版：直接呼叫本機官方 d2 CLI
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(move || {
            use std::io::Write;
            use std::process::{Command, Stdio};

            let outcome = Command::new("d2")
                .args(["-", "-"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .and_then(|mut child| {
                    if let Some(mut stdin) = child.stdin.take() {
                        let _ = stdin.write_all(code_owned.as_bytes());
                    }
                    child.wait_with_output()
                });

            if let Ok(mut res) = result_clone.lock() {
                match outcome {
                    Ok(out) if out.status.success() => {
                        let svg = String::from_utf8_lossy(&out.stdout).to_string();
                        *res = RenderResult::Success(svg);
                    }
                    Ok(out) => {
                        let err = String::from_utf8_lossy(&out.stderr).to_string();
                        *res = RenderResult::Error(format!("D2 語法錯誤:\n{err}"));
                    }
                    Err(e) => {
                        *res = RenderResult::Error(format!("無法執行 d2 指令: {e}"));
                    }
                }
            }
            ctx_clone.request_repaint();
        });
    }
}

impl EditorWindow for PreviewWindow {
    fn title(&self) -> &'static str {
        "🖼 D2 結果"
    }

    fn ui(&mut self, ui: &mut egui::Ui, state: &mut EditorState) {
        let mut need_rerender = self.last_rendered_code != state.d2_code;
        let mut download_clicked = false;

        // 先檢查目前是否已有成功編譯出來的 SVG（決定輸出按鈕是否可點擊）
        let current_svg = if let Ok(status) = self.result.lock() {
            if let RenderResult::Success(svg) = &*status {
                Some(svg.clone())
            } else {
                None
            }
        } else {
            None
        };

        // 並排顯示「🔄 重新渲染」與「💾 輸出 SVG」按鈕
        ui.horizontal(|ui| {
            if ui.button("🔄 重新渲染").clicked() {
                need_rerender = true;
            }

            if ui
                .add_enabled(current_svg.is_some(), egui::Button::new("💾 輸出 SVG"))
                .clicked()
            {
                download_clicked = true;
            }
        });

        if download_clicked {
            if let Some(svg_str) = current_svg {
                #[cfg(target_arch = "wasm32")]
                download_svg_js("diagram.svg", &svg_str);

                #[cfg(not(target_arch = "wasm32"))]
                let _ = std::fs::write("diagram.svg", &svg_str);
            }
        }

        if need_rerender {
            self.trigger_render(ui.ctx(), &state.d2_code);
        }

        ui.separator();

        // 取得預覽區域的精準視窗座標，並預留空間
        let rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, egui::Sense::hover());

        let status = self.result.lock().unwrap();
        match &*status {
            RenderResult::Idle => {
                #[cfg(target_arch = "wasm32")]
                sync_svg_overlay_js(None, 0.0, 0.0, 0.0, 0.0, false);
                ui.label("等待渲染...");
            }
            RenderResult::Loading => {
                if let Some(prev_svg) = &self.last_valid_svg {
                    // 如果有上一次的舊圖，就讓舊圖繼續留在畫面上（第 6 個參數維持 true）
                    #[cfg(target_arch = "wasm32")]
                    sync_svg_overlay_js(
                        Some(prev_svg),
                        rect.min.x,
                        rect.min.y,
                        rect.width(),
                        rect.height(),
                        true,
                    );
                } else {
                    // 只有在剛打開網頁、完全沒有舊圖時，才隱藏 iframe 並顯示轉圈圈
                    #[cfg(target_arch = "wasm32")]
                    sync_svg_overlay_js(None, 0.0, 0.0, 0.0, 0.0, false);
                    ui.centered_and_justified(|ui| {
                        ui.spinner();
                    });
                }

                // #[cfg(target_arch = "wasm32")]
                // sync_svg_overlay_js(None, 0.0, 0.0, 0.0, 0.0, false);
                // ui.horizontal(|ui| {
                //     ui.spinner();
                //     ui.label("正在使用官方 D2 引擎渲染...");
                // });
            }
            RenderResult::Error(err) => {
                #[cfg(target_arch = "wasm32")]
                sync_svg_overlay_js(None, 0.0, 0.0, 0.0, 0.0, false);
                ui.colored_label(egui::Color32::LIGHT_RED, err);
            }
            RenderResult::Success(svg_str) => {
                self.last_valid_svg = Some(svg_str.clone());
                let mut flag = self.needs_dom_update.lock().unwrap();
                let content = if *flag {
                    *flag = false;
                    Some(svg_str.as_str())
                } else {
                    None
                };
                #[cfg(target_arch = "wasm32")]
                {
                    sync_svg_overlay_js(
                        content,
                        rect.min.x,
                        rect.min.y,
                        rect.width(),
                        rect.height(),
                        true,
                    );
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub fn hide_svg_overlay() {
    sync_svg_overlay_js(None, 0.0, 0.0, 0.0, 0.0, false);
}
