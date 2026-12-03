use crate::events::keyboard::KeyboardHandler;
use crate::ir::{D2Ir, D2Shape}; // 依你實際模組路徑調整
use eframe::egui;

const CONFIRM_KEY: &str = "node_toolbox_confirm_delete";

#[derive(Default)]
pub struct NodeToolbox {
    pub need_sync: bool,
    pub deleted: bool,
}

impl NodeToolbox {
    /// 渲染選中節點時的工具列，回傳 `true` 代表資料有變更需要同步
    pub fn render_node_toolbox(ui: &mut egui::Ui, ir: &mut D2Ir, sel_id: String) -> NodeToolbox {
        let mut res = Self::default();
        let confirm_id = egui::Id::unique(CONFIRM_KEY).with(sel_id.clone());
        let mut is_confirming = ui
            .data_mut(|d| d.get_temp::<bool>(confirm_id))
            .unwrap_or(false);

        ui.separator();
        let containers = ir.list_containers();
        let current_parent = ir.find_parent_id(&sel_id);

        ui.horizontal_wrapped(|ui| {
            // 順手在第一次 update_node 時就把 `is_cont` 與 `is_image` 一起讀出來，省去第二次查表！
            let mut is_cont = false;
            let mut is_image = false;

            ir.update_node(&sel_id, |node| {
                ui.label(format!("ID: {sel_id}"));
                if ui.small_button("✏").on_hover_text("修改節點 ID").clicked() {
                    crate::components::rename_node_modal::open_rename_node_popup(ui, &sel_id);
                }
                ui.label("名稱:");
                res.need_sync |= ui
                    .add(egui::TextEdit::singleline(&mut node.label).desired_width(95.0))
                    .changed();

                egui::ComboBox::from_id_salt("shape_combo")
                    .selected_text(node.shape.display_name())
                    .width(125.0)
                    .show_ui(ui, |ui| {
                        for shape in D2Shape::available_shapes(node.is_container) {
                            res.need_sync |= ui
                                .selectable_value(&mut node.shape, shape, shape.display_name())
                                .changed();
                        }
                    });

                is_cont = node.is_container;
                is_image = node.shape == D2Shape::Image;
            });

            // 容器開關
            let resp = ui.add_enabled(!is_image, egui::Checkbox::new(&mut is_cont, "📦 容器"));
            if resp.changed() {
                ir.set_node_container(&sel_id, is_cont);
                res.need_sync = true;
            } else if is_image {
                resp.on_disabled_hover_text("⚠ D2 語法限制：image 形狀不能作為容器");
            }

            // 所屬群組（父容器）選單
            let parent_label = current_parent
                .as_ref()
                .and_then(|pid| containers.iter().find(|(id, _)| id == pid))
                .map_or("無 (頂層)".to_string(), |(_, lbl)| format!("📦 {lbl}"));

            let mut next_parent = current_parent.clone();
            egui::ComboBox::from_id_salt("parent_combo")
                .selected_text(format!("群組: {parent_label}"))
                .width(120.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut next_parent, None, "無 (頂層)");
                    for (cid, clbl) in &containers {
                        if cid != &sel_id {
                            ui.selectable_value(
                                &mut next_parent,
                                Some(cid.clone()),
                                format!("📦 {clbl}"),
                            );
                        }
                    }
                });
            if next_parent != current_parent {
                ir.move_node_to_container(&sel_id, next_parent.as_deref());
                res.need_sync = true;
            }

            // // 刪除節點按鈕（直接透過 &mut Option<String> 清空選取狀態！）
            // if ui.button("🗑 刪除").clicked() {
            //     ir.remove_node_safe(&sel_id);
            //     deleted = true;
            //     need_sync = true;
            // }
            if ui.button("🗑 刪除").clicked() || KeyboardHandler::is_delete_pressed(ui) {
                is_confirming = true;
            }
        });
        if is_confirming {
            let mut win_open = true;
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));

            egui::Window::new("⚠ 確認刪除節點")
                .id(confirm_id.with("win"))
                .open(&mut win_open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ui.ctx(), |ui| {
                    ui.label(format!("確定要刪除節點「{sel_id}」嗎？"));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("🗑 確認刪除").clicked() || enter {
                            ir.remove_node_safe(&sel_id);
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

        // 3. 更新或清除確認狀態
        if is_confirming && !res.deleted {
            ui.data_mut(|d| d.insert_temp(confirm_id, true));
        } else {
            ui.data_mut(|d| d.remove::<bool>(confirm_id));
        }
        // NodeToolbox {
        //     need_sync: need_sync,
        //     deleted: deleted,
        // }
        res
    }
}
