use crate::events::keyboard::KeyboardHandler;
use crate::ir::{ArrowType, D2Ir};
use eframe::egui;

const CONFIRM_KEY: &str = "edge_toolbox_confirm_delete";

#[derive(Default)]
pub struct EdgeToolbox {
    pub need_sync: bool,
    pub deleted: bool,
}

impl EdgeToolbox {
    pub fn render_edge_toolbox(ui: &mut egui::Ui, ir: &mut D2Ir, edge_id: String) -> EdgeToolbox {
        let mut res = EdgeToolbox::default();
        let confirm_id = egui::Id::unique(CONFIRM_KEY).with(&edge_id);
        let mut is_confirming = ui
            .data_mut(|d| d.get_temp::<bool>(confirm_id))
            .unwrap_or(false);

        ui.separator();

        if let Some(edge) = ir.edges.iter_mut().find(|e| e.id == edge_id) {
            ui.horizontal_wrapped(|ui| {
                ui.label("文字:");
                res.need_sync |= ui
                    .add(egui::TextEdit::singleline(&mut edge.label).desired_width(100.0))
                    .changed();

                egui::ComboBox::from_id_salt("arrow_combo")
                    .selected_text(edge.arrow.as_d2())
                    .width(65.0)
                    .show_ui(ui, |ui| {
                        for &arrow in ArrowType::ALL {
                            res.need_sync |= ui
                                .selectable_value(&mut edge.arrow, arrow, arrow.as_d2())
                                .changed();
                        }
                    });

                res.need_sync |= ui.checkbox(&mut edge.animated, "⚡ 流動").changed();

                // 1. 點擊「🗑 刪除連線」按鈕 OR 按下鍵盤 Delete 鍵，都開啟確認框！
                if ui.button("🗑 刪除連線").clicked() || KeyboardHandler::is_delete_pressed(ui)
                {
                    is_confirming = true;
                }
            });

            ui.horizontal_wrapped(|ui| {
                ui.label("顏色:");
                let mut rgb = parse_hex_color(edge.stroke.as_deref().unwrap_or("#3b82f6"));
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    let [r, g, b] = rgb;
                    edge.stroke = Some(format!("#{r:02x}{g:02x}{b:02x}"));
                    res.need_sync = true;
                }

                const EDGE_COLORS: &[(&str, &str)] = &[
                    ("正紅", "#ef4444"),
                    ("亮橙", "#f97316"),
                    ("金黃", "#eab308"),
                    ("翠綠", "#22c55e"),
                    ("天藍", "#3b82f6"),
                    ("羅蘭紫", "#a855f7"),
                    ("純黑", "#000000"),
                ];
                for &(name, hex) in EDGE_COLORS {
                    let [r, g, b] = parse_hex_color(hex);
                    let col = egui::Color32::from_rgb(r, g, b);
                    let (rect, resp) =
                        ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::click());
                    ui.painter().rect_filled(rect, 3.0, col);
                    if resp.on_hover_text(name).clicked() {
                        edge.stroke = Some(hex.to_string());
                        res.need_sync = true;
                    }
                }

                if edge.stroke.is_some()
                    && ui
                        .small_button("✕")
                        .on_hover_text("恢復預設連線顏色")
                        .clicked()
                {
                    edge.stroke = None;
                    res.need_sync = true;
                }

                ui.separator();

                ui.label("粗細:");
                let mut w_val: u32 = edge
                    .stroke_width
                    .as_deref()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                if ui
                    .add(
                        egui::DragValue::new(&mut w_val)
                            .range(0..=15)
                            .speed(0.2)
                            .suffix("px"),
                    )
                    .on_hover_text("設為 0 表示預設線條粗細")
                    .changed()
                {
                    edge.stroke_width = if w_val == 0 {
                        None
                    } else {
                        Some(w_val.to_string())
                    };
                    res.need_sync = true;
                }
            });
        }

        // 2. 彈出置中確認視窗（支援 Enter 確認 / Esc 取消）
        if is_confirming {
            let mut win_open = true;
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));

            egui::Window::new("⚠ 確認刪除連線")
                .id(confirm_id.with("win"))
                .open(&mut win_open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ui.ctx(), |ui| {
                    ui.label(format!("確定要刪除連線「{edge_id}」嗎？"));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("🗑 確認刪除").clicked() || enter {
                            ir.edges.retain(|e| e.id != edge_id);
                            res.need_sync = true;
                            res.deleted = true;
                            is_confirming = false;
                        }
                        if ui.button("取消").clicked() || esc {
                            is_confirming = false;
                        }
                    });
                });

            if !win_open {
                is_confirming = false;
            }
        }

        // 3. 同步或清理臨時確認狀態
        if is_confirming && !res.deleted {
            ui.data_mut(|d| d.insert_temp(confirm_id, true));
        } else {
            ui.data_mut(|d| d.remove::<bool>(confirm_id));
        }

        res
    }
}

fn parse_hex_color(hex: &str) -> [u8; 3] {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        ) {
            return [r, g, b];
        }
    }
    [59, 130, 246]
}
