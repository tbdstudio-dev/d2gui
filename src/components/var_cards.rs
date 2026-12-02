use crate::ir::{CustomVar, D2Vars, IrNode};
use eframe::egui;
use std::collections::{BTreeMap, HashMap};

const POPUP_ID_KEY: &str = "add_var_popup_state";

#[derive(Clone, Default)]
struct AddVarPopupState {
    open: bool,
    name: String,
    value: String,
    need_focus: bool,
}

/// 觸發打開「新增變數」迷你小窗（供底部 var 按鈕呼叫）
pub fn open_add_var_popup(ui: &mut egui::Ui, vars: &D2Vars) {
    let seed = ui.input(|i| (i.time * 10000.0) as u64);
    let default_name = vars.next_random_name(seed);
    ui.data_mut(|d| {
        d.insert_temp(
            egui::Id::unique(POPUP_ID_KEY),
            AddVarPopupState {
                open: true,
                name: default_name,
                value: String::new(),
                need_focus: true,
            },
        );
    });
}

/// 渲染「新增變數 (var)」迷你彈出小窗
pub fn render_add_var_popup(ui: &mut egui::Ui, vars: &mut D2Vars, need_sync: &mut bool) {
    let popup_id = egui::Id::unique(POPUP_ID_KEY);
    let mut popup = ui
        .data_mut(|d| d.get_temp::<AddVarPopupState>(popup_id))
        .unwrap_or_default();
    if !popup.open {
        return;
    }

    let mut win_open = true;
    let mut should_close = false;

    egui::Window::new("新增變數 (var)")
        .open(&mut win_open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ui, |ui| {
            let clean = popup.name.trim().replace(' ', "-");
            let is_dup = vars.custom_vars.contains_key(&clean);
            let is_valid = !clean.is_empty() && !is_dup;

            ui.horizontal(|ui| {
                ui.label("名稱:");
                let resp = ui.add(egui::TextEdit::singleline(&mut popup.name).desired_width(130.0));
                if popup.need_focus {
                    resp.request_focus();
                    popup.need_focus = false;
                }

                if ui
                    .button("🎲")
                    .on_hover_text("產生不重複亂數名稱")
                    .clicked()
                {
                    let seed = ui.input(|i| (i.time * 10000.0) as u64);
                    popup.name = vars.next_random_name(seed);
                }

                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && is_valid {
                    vars.custom_vars.insert(
                        clean.clone(),
                        CustomVar {
                            value: popup.value.trim().to_string(),
                            ..Default::default()
                        },
                    );
                    *need_sync = true;
                    should_close = true;
                }
            });

            ui.horizontal(|ui| {
                ui.label("數值:");
                let val_resp = ui.add(
                    egui::TextEdit::singleline(&mut popup.value)
                        .hint_text("選填...")
                        .desired_width(162.0),
                );
                if val_resp.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && is_valid
                {
                    vars.custom_vars.insert(
                        clean.clone(),
                        CustomVar {
                            value: popup.value.trim().to_string(),
                            ..Default::default()
                        },
                    );
                    *need_sync = true;
                    should_close = true;
                }
            });

            if is_dup {
                ui.colored_label(egui::Color32::from_rgb(248, 113, 113), "⚠ 此變數名稱已存在");
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(is_valid, egui::Button::new("建立卡牌"))
                    .clicked()
                {
                    vars.custom_vars.insert(
                        clean,
                        CustomVar {
                            value: popup.value.trim().to_string(),
                            ..Default::default()
                        },
                    );
                    *need_sync = true;
                    should_close = true;
                }
                if ui.button("取消").clicked() {
                    should_close = true;
                }
            });
        });

    if !win_open || should_close {
        ui.data_mut(|d| d.remove::<AddVarPopupState>(popup_id));
    } else {
        ui.data_mut(|d| d.insert_temp(popup_id, popup));
    }
}

/// 渲染畫布內底部的直立變數卡牌列，並回傳每張卡牌頂端中心座標
/// 渲染畫布內底部的直立變數卡牌列，並回傳每張卡牌頂端中心座標
pub fn render_canvas_var_cards(
    ui: &mut egui::Ui,
    vars: &mut BTreeMap<String, CustomVar>,
    ref_counts: &HashMap<String, usize>,
    need_sync: &mut bool,
) -> HashMap<String, egui::Pos2> {
    let mut card_anchors = HashMap::new();
    let mut remove_key = None;
    let is_dark = ui.visuals().dark_mode;

    egui::ScrollArea::horizontal()
        .id_salt("canvas_var_cards_scroll")
        .show(ui, |ui| {
            // 強制頂端對齊，避免卡片縮小時往右排變成階梯狀往下掉
            ui.with_layout(egui::Layout::left_to_right(egui::Align::TOP), |ui| {
                for (k, var) in vars.iter_mut() {
                    let ref_count = ref_counts.get(k).copied().unwrap_or(0);
                    let can_delete = ref_count == 0;

                    let (border_col, card_bg) = if var.enabled {
                        if is_dark {
                            (
                                egui::Color32::from_gray(110),
                                egui::Color32::from_rgb(32, 35, 42),
                            )
                        } else {
                            (
                                egui::Color32::from_rgb(100, 116, 139),
                                egui::Color32::from_rgb(241, 245, 249),
                            )
                        }
                    } else if is_dark {
                        (
                            egui::Color32::from_gray(55),
                            egui::Color32::from_rgb(24, 26, 30),
                        )
                    } else {
                        (
                            egui::Color32::from_rgb(203, 213, 225),
                            egui::Color32::from_rgb(226, 232, 240),
                        )
                    };

                    let syntax_box_bg = if is_dark {
                        egui::Color32::from_rgb(24, 26, 32)
                    } else {
                        egui::Color32::from_rgb(226, 232, 240)
                    };
                    let syntax_box_border = if is_dark {
                        egui::Color32::from_gray(60)
                    } else {
                        egui::Color32::from_rgb(148, 163, 184)
                    };

                    let card_resp = egui::Frame::new()
                        .corner_radius(5.0)
                        .fill(card_bg)
                        .stroke(egui::Stroke::new(1.0, border_col))
                        .inner_margin(egui::Margin::same(3))
                        .show(ui, |ui| {
                            ui.set_min_size(egui::vec2(86.0, 82.0));
                            ui.set_max_size(egui::vec2(86.0, 82.0));
                            ui.spacing_mut().item_spacing.y = 2.0;

                            ui.vertical(|ui| {
                                // 1. 頂部標題列
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(k).strong().size(11.0));
                                    if ref_count > 0 {
                                        ui.label(
                                            egui::RichText::new(format!("🔗{ref_count}"))
                                                .weak()
                                                .size(10.0),
                                        );
                                    }
                                    let del_btn =
                                        ui.add_enabled(can_delete, egui::Button::new("✕").small());
                                    if del_btn.clicked() {
                                        remove_key = Some(k.clone());
                                    } else if !can_delete {
                                        del_btn.on_disabled_hover_text(format!(
                                            "🔒 尚有 {ref_count} 個物件正在使用 ${{{k}}}，請先移除引用再刪除"
                                        ));
                                    }
                                });

                                // 2. 中央展示框：${var} 引用語法（點擊可複製）
                                egui::Frame::new()
                                    .corner_radius(3.0)
                                    .fill(syntax_box_bg)
                                    .stroke(egui::Stroke::new(1.0, syntax_box_border))
                                    .inner_margin(egui::Margin::same(2))
                                    .show(ui, |ui| {
                                        ui.set_min_size(egui::vec2(80.0, 20.0));
                                        ui.set_max_size(egui::vec2(80.0, 20.0));
                                        ui.centered_and_justified(|ui| {
                                            let syntax = format!("${{{k}}}");
                                            let lbl = egui::Label::new(
                                                egui::RichText::new(&syntax).monospace().size(10.0),
                                            )
                                            .sense(egui::Sense::click());
                                            if ui
                                                .add(lbl)
                                                .on_hover_text("點擊複製引用語法")
                                                .clicked()
                                            {
                                                ui.ctx().copy_text(syntax);
                                            }
                                        });
                                    });

                                // 3. 底部變數值輸入 + 啟用 / 關聯虛細線雙開關
                                *need_sync |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut var.value)
                                            .font(egui::FontId::proportional(10.5))
                                            .hint_text("value...")
                                            .desired_width(80.0),
                                    )
                                    .changed();

                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    *need_sync |= ui
                                        .checkbox(
                                            &mut var.enabled,
                                            egui::RichText::new("on").size(10.0),
                                        )
                                        .changed();
                                    ui.checkbox(
                                        &mut var.show_links,
                                        egui::RichText::new("related").size(10.0),
                                    );
                                });
                            });
                        });

                    card_anchors.insert(k.clone(), card_resp.response.rect.center_top());
                }
            });
        });

    if let Some(rk) = remove_key {
        vars.remove(&rk);
        *need_sync = true;
    }

    card_anchors
}

/// 在畫布上繪製「變數卡牌頂端 -> 引用 ${var} 的節點」紫色關聯虛細線（雙模式高對比）
pub fn draw_var_dashed_links(
    painter: &egui::Painter,
    is_dark: bool,
    vars: &BTreeMap<String, CustomVar>,
    card_anchors: &HashMap<String, egui::Pos2>,
    nodes: &[IrNode],
    node_rects: &HashMap<String, egui::Rect>,
    edges: &[crate::ir::IrEdge],
    edge_layouts: &HashMap<String, crate::ir::EdgeLayout>,
) {
    let link_color = if is_dark {
        egui::Color32::from_rgba_unmultiplied(192, 132, 252, 180)
    } else {
        egui::Color32::from_rgba_unmultiplied(124, 58, 237, 210) // 白天模式：飽和深紫羅蘭，白底上超清晰！
    };
    let stroke = egui::Stroke::new(1.5, link_color);

    for (key, var) in vars {
        if !var.show_links {
            continue;
        }
        let Some(&start_pos) = card_anchors.get(key) else {
            continue;
        };
        let token = format!("${{{key}}}");

        // 1. 連向引用此變數的節點（方塊底部中心）
        collect_var_targets(nodes, &token, &mut |node_id| {
            if let Some(&target_rect) = node_rects.get(node_id) {
                let end_pos = target_rect.center_bottom();
                painter.add(egui::Shape::dashed_line(
                    &[start_pos, end_pos],
                    stroke,
                    6.0,
                    4.0,
                ));
                painter.circle_filled(end_pos, 3.5, link_color);
            }
        });

        // 2. 連向引用此變數的連線（箭頭中點膠囊）
        for edge in edges {
            if edge.label.contains(&token) {
                if let Some(layout) = edge_layouts.get(&edge.id) {
                    painter.add(egui::Shape::dashed_line(
                        &[start_pos, layout.badge_mid],
                        stroke,
                        6.0,
                        4.0,
                    ));
                    painter.circle_filled(layout.badge_mid, 3.5, link_color);
                }
            }
        }
    }
}

fn collect_var_targets<F: FnMut(&str)>(nodes: &[IrNode], token: &str, on_match: &mut F) {
    for n in nodes {
        let hit_label = n.label.contains(token);
        let hit_color = n.fill_color.as_deref().is_some_and(|c| c.contains(token));
        if hit_label || hit_color {
            on_match(&n.id);
        }
        collect_var_targets(&n.children, token, on_match);
    }
}
