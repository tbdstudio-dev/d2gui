use crate::ir::{D2_THEMES, D2Ir, Direction, LayoutEngine}; // 依你實際模組路徑調整
use eframe::egui;

/// 渲染頂部全域工具列，回傳 `true` 代表設定有變更需要重新同步 D2 / SVG
pub fn render_top_toolbar(ui: &mut egui::Ui, ir: &mut D2Ir) -> bool {
    let mut need_sync = false;

    ui.horizontal_wrapped(|ui| {
        if ui.button("📥 匯入 .d2").clicked() {
            crate::components::import_modal::open_import_modal(ui);
        }
        if ui.button("➕ Shape").clicked() {
            crate::components::add_obj_modal::open_add_obj_popup(ui, ir);
        }

        ui.separator();

        // 1. 手繪風開關
        need_sync |= ui
            .checkbox(&mut ir.config.vars.d2_config.sketch, "✏ 手繪風")
            .changed();

        // 2. 排版引擎選單 (Dagre / ELK)
        let engine = &mut ir.config.vars.d2_config.layout_engine;
        egui::ComboBox::from_id_salt("engine_combo")
            .selected_text(engine.map_or("引擎: 預設", |e| e.label()))
            .width(105.0)
            .show_ui(ui, |ui| {
                need_sync |= ui.selectable_value(engine, None, "引擎: 預設").changed();
                for &e in LayoutEngine::ALL {
                    need_sync |= ui.selectable_value(engine, Some(e), e.label()).changed();
                }
            });

        // 3. 官方主題配色選單 (theme-id)
        let theme = &mut ir.config.vars.d2_config.theme_id;
        let theme_text = theme
            .and_then(|id| {
                D2_THEMES
                    .iter()
                    .find(|&&(tid, _)| tid == id)
                    .map(|&(_, lbl)| lbl)
            })
            .unwrap_or("主題: 預設");
        egui::ComboBox::from_id_salt("theme_combo")
            .selected_text(theme_text)
            .width(150.0)
            .show_ui(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(280.0)
                    .show(ui, |ui| {
                        need_sync |= ui.selectable_value(theme, None, "主題: 預設").changed();
                        for &(id, lbl) in D2_THEMES {
                            need_sync |= ui.selectable_value(theme, Some(id), lbl).changed();
                        }
                    });
            });

        // 4. 排版方向選單 (direction)
        let dir = &mut ir.config.direction;
        egui::ComboBox::from_id_salt("dir_combo")
            .selected_text(dir.map_or("排版: 預設", |d| d.label()))
            .width(120.0)
            .show_ui(ui, |ui| {
                need_sync |= ui.selectable_value(dir, None, "排版: 預設").changed();
                for &d in Direction::ALL {
                    need_sync |= ui.selectable_value(dir, Some(d), d.label()).changed();
                }
            });
    });

    need_sync
}
