use crate::ir::{D2Ir, D2Shape, IrNode};
use eframe::egui;

const OBJ_POPUP_KEY: &str = "add_obj_popup_state";

#[derive(Clone)]
pub struct AddObjPopupState {
    open: bool,
    obj_id: String,   // 物件識別碼 (obj name)
    label: String,    // 顯示名稱 (rep name)
    shape: D2Shape,   // 形狀
    icon_url: String, // 當 shape == Image 時必填
    width: String,    // 選填寬度 (px)
    height: String,   // 選填高度 (px)
    need_focus: bool,
}

impl AddObjPopupState {
    pub fn get_open_state(&self) -> bool {
        self.open
    }
}
impl Default for AddObjPopupState {
    fn default() -> Self {
        Self {
            open: false,
            obj_id: String::new(),
            label: String::new(),
            shape: D2Shape::Rectangle,
            icon_url: "".to_string(),
            width: String::new(),
            height: String::new(),
            need_focus: false,
        }
    }
}

/// 打開「新增物件 (obj)」視窗
pub fn open_add_obj_popup(ui: &mut egui::Ui, ir: &D2Ir) {
    let seed = ui.input(|i| (i.time * 10000.0) as u64);
    let default_id = ir.next_random_node_id(seed);
    ui.data_mut(|d| {
        d.insert_temp(
            egui::Id::unique(OBJ_POPUP_KEY),
            AddObjPopupState {
                open: true,
                obj_id: default_id,
                need_focus: true,
                ..Default::default()
            },
        );
    });
}

/// 渲染「新增物件 (obj)」獨立視窗
pub fn render_add_obj_popup(ui: &mut egui::Ui, ir: &mut D2Ir, need_sync: &mut bool) {
    let popup_id = egui::Id::unique(OBJ_POPUP_KEY);
    let mut popup = ui
        .data_mut(|d| d.get_temp::<AddObjPopupState>(popup_id))
        .unwrap_or_default();
    if !popup.open {
        return;
    }

    let mut win_open = true;
    let mut should_close = false;

    egui::Window::new("新增物件 (obj)")
        .open(&mut win_open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ui, |ui| {
            let clean_id = popup.obj_id.trim().replace(' ', "_").replace('.', "_");
            let is_dup = ir.has_node_id(&clean_id);
            let missing_icon = popup.shape == D2Shape::Image && popup.icon_url.trim().is_empty();
            let is_valid = !clean_id.is_empty() && !is_dup && !missing_icon;

            egui::Grid::new("add_obj_grid")
                .num_columns(2)
                .spacing([10.0, 8.0])
                .show(ui, |ui| {
                    // 1. 物件識別碼 (obj name)
                    ui.label("物件 ID (obj):");
                    ui.horizontal(|ui| {
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut popup.obj_id).desired_width(135.0),
                        );
                        if popup.need_focus {
                            resp.request_focus();
                            popup.need_focus = false;
                        }
                        if ui.button("🎲").on_hover_text("產生不重複 ID").clicked() {
                            let seed = ui.input(|i| (i.time * 10000.0) as u64);
                            popup.obj_id = ir.next_random_node_id(seed);
                        }
                    });
                    ui.end_row();

                    // 2. 顯示名稱 (rep name)
                    ui.label("顯示名稱 (rep):");
                    ui.add(
                        egui::TextEdit::singleline(&mut popup.label)
                            .hint_text("留空則同物件 ID...")
                            .desired_width(168.0),
                    );
                    ui.end_row();

                    // 3. 形狀選擇 (D2Shape)
                    ui.label("形狀 (shape):");
                    egui::ComboBox::from_id_salt("add_obj_shape_combo")
                        .selected_text(popup.shape.as_d2())
                        .width(168.0)
                        .show_ui(ui, |ui| {
                            for s in D2Shape::ALL {
                                ui.selectable_value(&mut popup.shape, *s, s.as_d2());
                            }
                        });
                    ui.end_row();

                    // 4. 當選為 Image 時，顯示必填的 icon URL 與預設圖示快捷鍵

                    ui.label("圖示 URL (必填):");
                    ui.vertical(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut popup.icon_url).desired_width(168.0),
                        );
                        ui.horizontal(|ui| {
                            if ui.small_button("🖥 Server").clicked() {
                                popup.icon_url =
                                    "https://icons.d2lang.com/tech/022-server.svg".into();
                            }
                            if ui.small_button("🗄 DB").clicked() {
                                popup.icon_url =
                                    "https://icons.d2lang.com/essentials/119-database.svg".into();
                            }
                            if ui.small_button("🐳 Docker").clicked() {
                                popup.icon_url = "https://icons.d2lang.com/dev/docker.svg".into();
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.weak("尋找圖示：");
                            if ui
                                .link("開啟D2官方圖示庫 ↗")
                                .on_hover_text("D2 官方免費 SVG 圖示庫")
                                .clicked()
                            {
                                ui.ctx()
                                    .open_url(egui::OpenUrl::new_tab("https://icons.d2lang.com/"));
                            }
                        });
                    });
                    ui.end_row();

                    // 5. 尺寸設定 (width / height，選填)
                    ui.label("尺寸 (W × H):");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut popup.width)
                                .hint_text("寬(自動)")
                                .desired_width(72.0),
                        );
                        ui.label("×");
                        ui.add(
                            egui::TextEdit::singleline(&mut popup.height)
                                .hint_text("高(自動)")
                                .desired_width(72.0),
                        );
                    });
                    ui.end_row();
                });

            if is_dup {
                ui.colored_label(egui::Color32::from_rgb(248, 113, 113), "⚠ 此物件 ID 已存在");
            }
            if missing_icon {
                ui.colored_label(
                    egui::Color32::from_rgb(248, 113, 113),
                    "⚠ image 形狀必須填寫圖示 URL",
                );
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(is_valid, egui::Button::new("建立物件"))
                    .clicked()
                {
                    let final_label = if popup.label.trim().is_empty() {
                        clean_id.clone()
                    } else {
                        popup.label.trim().to_string()
                    };

                    // 自動錯開新物件畫布座標，避免全部疊在左上角
                    let offset = (ir.nodes.len() as f32) * 28.0;
                    let mut node = IrNode::new(
                        clean_id,
                        final_label,
                        popup.shape,
                        None,
                        80.0 + offset,
                        80.0 + offset,
                    );
                    if popup.icon_url.trim().len() > 0 {
                        node.icon_url = Some(popup.icon_url.trim().to_string());
                    }
                    // node.width = popup.width.trim().parse::<u32>().ok();
                    // node.height = popup.height.trim().parse::<u32>().ok();

                    ir.nodes.push(node);
                    *need_sync = true;
                    should_close = true;
                }
                if ui.button("取消").clicked() {
                    should_close = true;
                }
            });
        });

    if !win_open || should_close {
        ui.data_mut(|d| d.remove::<AddObjPopupState>(popup_id));
    } else {
        ui.data_mut(|d| d.insert_temp(popup_id, popup));
    }
}
