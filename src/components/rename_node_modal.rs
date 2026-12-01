use crate::ir::{D2Ir, IrNode};
use eframe::egui;

#[derive(Clone, Default)]
struct RenameNodeState {
    open: bool,
    old_id: String,
    draft_id: String,
}

/// 開啟修改節點 ID 彈窗
pub fn open_rename_node_popup(ui: &egui::Ui, current_id: &str) {
    let id = egui::Id::unique("rename_node_modal_state");
    ui.data_mut(|d| {
        d.insert_temp(
            id,
            RenameNodeState {
                open: true,
                old_id: current_id.to_string(),
                draft_id: current_id.to_string(),
            },
        );
    });
}

fn id_exists(nodes: &[IrNode], target: &str) -> bool {
    nodes
        .iter()
        .any(|n| n.id == target || id_exists(&n.children, target))
}

/// 渲染修改節點 ID 彈窗（含空值／重複 ID 即時檢查 ＋ 自動同步連線與選取狀態）
pub fn render_rename_node_popup(
    ui: &egui::Ui,
    ir: &mut D2Ir,
    selected_node_id: &mut Option<String>,
    need_sync: &mut bool,
) {
    let id = egui::Id::unique("rename_node_modal_state");
    let mut state = ui
        .data(|d| d.get_temp::<RenameNodeState>(id))
        .unwrap_or_default();

    if !state.open {
        return;
    }

    let trimmed = state.draft_id.trim().to_string();
    let is_empty = trimmed.is_empty();
    let is_duplicate = trimmed != state.old_id && id_exists(&ir.nodes, &trimmed);
    let is_valid = !is_empty && !is_duplicate;

    let mut apply_rename = false;
    let mut close_modal = false;

    egui::Window::new("✏ 修改節點 ID")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ui.ctx(), |ui| {
            ui.horizontal(|ui| {
                ui.label("新 ID:");
                let resp =
                    ui.add(egui::TextEdit::singleline(&mut state.draft_id).desired_width(180.0));
                resp.request_focus();
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && is_valid {
                    apply_rename = true;
                }
            });

            if is_empty {
                ui.colored_label(egui::Color32::from_rgb(239, 68, 68), "⚠ ID 不能為空");
            } else if is_duplicate {
                ui.colored_label(
                    egui::Color32::from_rgb(239, 68, 68),
                    "⚠ 此 ID 已存在，請換一個名稱",
                );
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(is_valid, egui::Button::new("✅ 確認"))
                    .clicked()
                {
                    apply_rename = true;
                }
                if ui.button("取消").clicked() {
                    close_modal = true;
                }
            });
        });

    if apply_rename && is_valid {
        let new_id = trimmed.to_string();
        if new_id != state.old_id {
            ir.update_node(&state.old_id, |n| n.id = new_id.clone());
            for edge in &mut ir.edges {
                if edge.from == state.old_id {
                    edge.from = new_id.clone();
                }
                if edge.to == state.old_id {
                    edge.to = new_id.clone();
                }
            }
            if selected_node_id.as_deref() == Some(&state.old_id) {
                *selected_node_id = Some(new_id);
            }
            *need_sync = true;
        }
        close_modal = true;
    }

    if close_modal {
        state.open = false;
    }

    ui.data_mut(|d| d.insert_temp(id, state));
}
