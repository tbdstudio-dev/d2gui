use crate::ir::D2Ir;
use eframe::egui;
use std::sync::{Arc, Mutex};

const IMPORT_OPEN_KEY: &str = "d2_import_modal_open";

#[derive(Clone, Default)]
struct ImportModalState {
    code: String,
    error: Option<String>,
    loading: bool,
    result_slot: Arc<Mutex<Option<Result<D2Ir, String>>>>,
}

/// 在任意工具列按鈕點擊時呼叫，開啟匯入彈窗
pub fn open_import_modal(ui: &mut egui::Ui) {
    ui.data_mut(|d| d.insert_temp(egui::Id::unique(IMPORT_OPEN_KEY), true));
}

/// 在 diagram_editor.rs 渲染結尾呼叫，負責處理非同步回傳與繪製彈窗
pub fn render_import_modal(ui: &mut egui::Ui, ir: &mut D2Ir, need_sync: &mut bool) {
    let open_id = egui::Id::unique(IMPORT_OPEN_KEY);
    let state_id = egui::Id::unique("d2_import_modal_data");

    let mut modal_state = ui
        .data(|d| d.get_temp::<ImportModalState>(state_id))
        .unwrap_or_default();

    // 1. 每幀檢查：JS 的 d2.compile() 是否已經算完並丟進 result_slot？
    if let Some(res) = modal_state.result_slot.lock().unwrap().take() {
        modal_state.loading = false;
        match res {
            Ok(new_ir) => {
                *ir = new_ir;
                *need_sync = true; // 通知外面觸發同步！
                modal_state.error = None;
                ui.data_mut(|d| d.remove::<bool>(open_id));
            }
            Err(err) => {
                modal_state.error = Some(err);
            }
        }
    }

    let is_open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    if !is_open {
        ui.data_mut(|d| d.insert_temp(state_id, modal_state));
        return;
    }

    let mut win_open = true;
    egui::Window::new("📥 匯入現有 .d2 原始碼")
        .open(&mut win_open)
        .collapsible(false)
        .resizable(true)
        .default_size([440.0, 320.0])
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ui, |ui| {
            ui.weak("貼上標準 .d2 語法，系統將透過 D2 引擎自動解析節點結構與初始排版座標：");
            ui.add_space(6.0);

            egui::ScrollArea::vertical()
                .max_height(190.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut modal_state.code)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(f32::INFINITY)
                            .desired_rows(10)
                            .hint_text("例如：\nweb -> api: HTTPS\napi -> db: SQL"),
                    );
                });

            if let Some(err) = &modal_state.error {
                ui.add_space(4.0);
                ui.colored_label(egui::Color32::from_rgb(248, 113, 113), format!("❌ {err}"));
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let can_submit = !modal_state.loading && !modal_state.code.trim().is_empty();
                if ui
                    .add_enabled(can_submit, egui::Button::new("✨ 解析並匯入畫布"))
                    .clicked()
                {
                    modal_state.loading = true;
                    modal_state.error = None;
                    let slot = modal_state.result_slot.clone();
                    let src = modal_state.code.clone();
                    tracing::info!(src);
                    wasm_bindgen_futures::spawn_local(async move {
                        let js_val = crate::bridge::call_parse_d2(&src).await;
                        let parsed = match js_val {
                            Some(json_str) => D2Ir::from_compiled_json(&json_str, &src),
                            None => Err("JS 橋接回傳格式非字串".to_string()),
                        };
                        *slot.lock().unwrap() = Some(parsed);
                    });
                }

                if modal_state.loading {
                    ui.spinner();
                    ui.weak("正在編譯解析 D2 結構...");
                }
            });
        });

    if !win_open {
        ui.data_mut(|d| d.remove::<bool>(open_id));
    }
    ui.data_mut(|d| d.insert_temp(state_id, modal_state));
}
