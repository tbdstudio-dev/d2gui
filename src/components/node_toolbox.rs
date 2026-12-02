use crate::ir::{D2Ir, D2Shape}; // 依你實際模組路徑調整
use eframe::egui;

pub struct NodeToolbox {
    pub need_sync: bool,
    pub deleted: bool,
}

impl NodeToolbox {
    /// 渲染選中節點時的工具列，回傳 `true` 代表資料有變更需要同步
    pub fn render_node_toolbox(ui: &mut egui::Ui, ir: &mut D2Ir, sel_id: String) -> NodeToolbox {
        let mut need_sync = false;
        let mut deleted = false;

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
                need_sync |= ui
                    .add(egui::TextEdit::singleline(&mut node.label).desired_width(95.0))
                    .changed();

                egui::ComboBox::from_id_salt("shape_combo")
                    .selected_text(node.shape.display_name())
                    .width(125.0)
                    .show_ui(ui, |ui| {
                        for shape in D2Shape::available_shapes(node.is_container) {
                            need_sync |= ui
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
                need_sync = true;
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
                need_sync = true;
            }

            // 刪除節點按鈕（直接透過 &mut Option<String> 清空選取狀態！）
            if ui.button("🗑 刪除").clicked() {
                ir.remove_node_safe(&sel_id);
                deleted = true;
                need_sync = true;
            }
        });

        NodeToolbox {
            need_sync: need_sync,
            deleted: deleted,
        }
    }
}
