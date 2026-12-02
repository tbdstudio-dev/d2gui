use super::{EditorState, EditorWindow};
use crate::ir::{ArrowType, D2_THEMES, D2Shape, Direction, IrNode, LayoutEngine};
use eframe::egui;
use std::collections::HashMap;

pub struct DiagramEditorWindow {
    selected_node_id: Option<String>,
    selected_edge_id: Option<String>,
    connecting_from: Option<String>,
    zoom: f32,
}

impl Default for DiagramEditorWindow {
    fn default() -> Self {
        Self {
            selected_node_id: None,
            selected_edge_id: None,
            connecting_from: None,
            zoom: 1.0,
        }
    }
}

impl EditorWindow for DiagramEditorWindow {
    fn title(&self) -> &'static str {
        "🎨 圖形編輯器"
    }

    fn ui(&mut self, ui: &mut egui::Ui, state: &mut EditorState) {
        if self.zoom <= 0.0 {
            self.zoom = 1.0;
        }
        let mut need_sync = false;

        egui::Panel::bottom("diagram_bottom_bar")
            .default_size(32.0)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    if ui.button("➕ var").clicked() {
                        crate::components::open_add_var_popup(ui, &state.ir.config.vars);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button(format!("{:.0}%", self.zoom * 100.0))
                            .on_hover_text("點擊重置為 100%")
                            .clicked()
                        {
                            self.zoom = 1.0;
                        }
                        if ui.small_button("＋").on_hover_text("放大").clicked() {
                            self.zoom = (self.zoom + 0.1).clamp(0.4, 2.0);
                        }
                        ui.add(
                            egui::Slider::new(&mut self.zoom, 0.4..=2.0)
                                .show_value(false)
                                .trailing_fill(true),
                        );
                        if ui.small_button("－").on_hover_text("縮小").clicked() {
                            self.zoom = (self.zoom - 0.1).clamp(0.4, 2.0);
                        }
                    });
                });
            });

        // 1. 第一排工具列：單一 Shape 下拉選單 + 全域風格
        ui.horizontal_wrapped(|ui| {
            if ui.button("📥 匯入 .d2").clicked() {
                crate::components::import_modal::open_import_modal(ui);
            }
            if ui.button("➕ Shape").clicked() {
                crate::components::add_obj_modal::open_add_obj_popup(ui, &state.ir);
            }

            ui.separator();

            need_sync |= ui
                .checkbox(&mut state.ir.config.vars.d2_config.sketch, "✏ 手繪風")
                .changed();

            // 2. 排版引擎選單 (Dagre / ELK)
            let engine = &mut state.ir.config.vars.d2_config.layout_engine;
            let engine_text = match engine {
                None => "引擎: 預設",
                Some(o) => o.label(),
            };
            egui::ComboBox::from_id_salt("engine_combo")
                .selected_text(engine_text)
                .width(105.0)
                .show_ui(ui, |ui| {
                    need_sync |= ui.selectable_value(engine, None, "引擎: 預設").changed();
                    for e in LayoutEngine::ALL {
                        need_sync |= ui.selectable_value(engine, Some(*e), e.label()).changed();
                    }
                });

            // 3. 官方主題配色選單 (theme-id)
            let theme = &mut state.ir.config.vars.d2_config.theme_id;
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

            let dir_text = state
                .ir
                .config
                .direction
                .map_or("排版: 預設", |d| d.label());
            egui::ComboBox::from_id_salt("dir_combo")
                .selected_text(dir_text)
                .width(120.0)
                .show_ui(ui, |ui| {
                    need_sync |= ui
                        .selectable_value(&mut state.ir.config.direction, None, "排版: 預設")
                        .changed();
                    for dir in Direction::ALL {
                        need_sync |= ui
                            .selectable_value(
                                &mut state.ir.config.direction,
                                Some(*dir),
                                dir.label(),
                            )
                            .changed();
                    }
                });
        });
        // 2. 第二排動態屬性列（支援頂層與容器內節點）
        if let Some(sel_id) = self.selected_node_id.clone() {
            ui.separator();
            let containers = state.ir.list_containers();
            let current_parent = state.ir.find_parent_id(&sel_id);

            ui.horizontal_wrapped(|ui| {
                state.ir.update_node(&sel_id, |node| {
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
                            for &shape in D2Shape::ALL {
                                // 已經是容器時，不允許切換為 image 形狀
                                if node.is_container && shape == D2Shape::Image {
                                    continue;
                                }
                                need_sync |= ui
                                    .selectable_value(&mut node.shape, shape, shape.display_name())
                                    .changed();
                            }
                        });
                });

                let mut is_cont = false;
                let mut is_image = false;
                state.ir.update_node(&sel_id, |n| {
                    is_cont = n.is_container;
                    is_image = n.shape == crate::ir::D2Shape::Image;
                });

                let resp = ui.add_enabled(!is_image, egui::Checkbox::new(&mut is_cont, "📦 容器"));
                if resp.changed() {
                    state.ir.set_node_container(&sel_id, is_cont);
                    need_sync = true;
                } else if is_image {
                    resp.on_disabled_hover_text("⚠ D2 語法限制：image 形狀不能作為容器");
                }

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
                    state
                        .ir
                        .move_node_to_container(&sel_id, next_parent.as_deref());
                    need_sync = true;
                }

                if ui.button("🗑 刪除").clicked() {
                    state.ir.remove_node_safe(&sel_id);
                    self.selected_node_id = None;
                    need_sync = true;
                }
            });
            ui.horizontal(|ui| {
                state.ir.update_node(&sel_id, |node| {
                    ui.label("icon:");
                    let url: &mut String = node.icon_url.get_or_insert_with(String::new);
                    let changed = ui
                        .add(egui::TextEdit::singleline(url).desired_width(180.0))
                        .changed();
                    if url.trim().is_empty() {
                        node.icon_url = None;
                    }
                    need_sync |= changed;
                    ui.separator();

                    ui.label("W:");
                    let mut w_val = node.width.unwrap_or(0);
                    if ui
                        .add(
                            egui::DragValue::new(&mut w_val)
                                .range(0..=2000)
                                .speed(2.0)
                                .suffix("px"),
                        )
                        .on_hover_text("設為 0 表示自動寬度")
                        .changed()
                    {
                        node.width = if w_val == 0 { None } else { Some(w_val) };
                        need_sync = true;
                    }

                    ui.label("H:");
                    let mut h_val = node.height.unwrap_or(0);
                    if ui
                        .add(
                            egui::DragValue::new(&mut h_val)
                                .range(0..=2000)
                                .speed(2.0)
                                .suffix("px"),
                        )
                        .on_hover_text("設為 0 表示自動高度")
                        .changed()
                    {
                        node.height = if h_val == 0 { None } else { Some(h_val) };
                        need_sync = true;
                    }
                });
            });
            ui.horizontal(|ui| {
                state.ir.update_node(&sel_id, |node| {
                    ui.label("填色:");

                    let mut cur_rgb =
                        parse_hex_color(node.fill_color.as_deref().unwrap_or("#3b82f6"));
                    if ui.color_edit_button_srgb(&mut cur_rgb).changed() {
                        let [r, g, b] = cur_rgb;
                        node.fill_color = Some(format!("#{r:02x}{g:02x}{b:02x}"));
                        need_sync = true;
                    }

                    const PRESET_COLORS: &[(&str, &str)] = &[
                        ("天空藍", "#dbeafe"),
                        ("薄荷綠", "#dcfce7"),
                        ("暖琥珀", "#fef3c7"),
                        ("薰衣草", "#f3e8ff"),
                        ("珊瑚粉", "#ffe4e6"),
                    ];

                    for (name, hex) in PRESET_COLORS {
                        let [r, g, b] = parse_hex_color(hex);
                        let col = egui::Color32::from_rgb(r, g, b);
                        let (rect, resp) =
                            ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::click());
                        ui.painter().rect_filled(rect, 3.0, col);
                        if resp.on_hover_text(*name).clicked() {
                            node.fill_color = Some((*hex).to_string());
                            need_sync = true;
                        }
                    }

                    if node.fill_color.is_some() {
                        if ui.small_button("✕").on_hover_text("清除自訂顏色").clicked() {
                            node.fill_color = None;
                            need_sync = true;
                        }
                    }
                    ui.separator();
                    ui.label("字色:");
                    let mut font_rgb =
                        parse_hex_color(node.font_color.as_deref().unwrap_or("#1e293b"));

                    if ui.color_edit_button_srgb(&mut font_rgb).changed() {
                        let [r, g, b] = font_rgb;
                        node.font_color = Some(format!("#{r:02x}{g:02x}{b:02x}"));
                        need_sync = true;
                    }
                    const FONT_PRESET_COLORS: &[(&str, &str)] = &[
                        ("純白", "#ffffff"),
                        ("純黑", "#000000"),
                        ("正紅", "#ef4444"),
                        ("亮橙", "#f97316"),
                        ("金黃", "#eab308"),
                        ("翠綠", "#22c55e"),
                        ("天藍", "#3b82f6"),
                        ("靛藍", "#6366f1"),
                        ("羅蘭紫", "#a855f7"),
                    ];
                    for (name, hex) in FONT_PRESET_COLORS {
                        let [r, g, b] = parse_hex_color(hex);
                        let col = egui::Color32::from_rgb(r, g, b);
                        let (rect, resp) =
                            ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::click());
                        ui.painter().rect_filled(rect, 3.0, col);
                        if resp.on_hover_text(*name).clicked() {
                            node.font_color = Some((*hex).to_string());
                            need_sync = true;
                        }
                    }
                    if node.font_color.is_some() {
                        if ui.small_button("✕").on_hover_text("恢復預設字色").clicked() {
                            node.font_color = None;
                            need_sync = true;
                        }
                    }
                });
            });
        } else if let Some(edge_id) = self.selected_edge_id.clone() {
            ui.separator();
            let mut delete_edge = false;

            if let Some(edge) = state.ir.edges.iter_mut().find(|e| e.id == edge_id) {
                ui.horizontal_wrapped(|ui| {
                    ui.label("文字:");
                    need_sync |= ui
                        .add(egui::TextEdit::singleline(&mut edge.label).desired_width(100.0))
                        .changed();

                    egui::ComboBox::from_id_salt("arrow_combo")
                        .selected_text(edge.arrow.as_d2())
                        .width(65.0)
                        .show_ui(ui, |ui| {
                            for &arrow in ArrowType::ALL {
                                need_sync |= ui
                                    .selectable_value(&mut edge.arrow, arrow, arrow.as_d2())
                                    .changed();
                            }
                        });

                    need_sync |= ui.checkbox(&mut edge.animated, "⚡ 流動").changed();

                    if ui.button("🗑 刪除連線").clicked() {
                        delete_edge = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("顏色:");
                    let mut rgb = parse_hex_color(edge.stroke.as_deref().unwrap_or("#3b82f6"));
                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                        let [r, g, b] = rgb;
                        edge.stroke = Some(format!("#{r:02x}{g:02x}{b:02x}"));
                        need_sync = true;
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
                    for (name, hex) in EDGE_COLORS {
                        let [r, g, b] = parse_hex_color(hex);
                        let col = egui::Color32::from_rgb(r, g, b);
                        let (rect, resp) =
                            ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::click());
                        ui.painter().rect_filled(rect, 3.0, col);
                        if resp.on_hover_text(*name).clicked() {
                            edge.stroke = Some((*hex).to_string());
                            need_sync = true;
                        }
                    }

                    if edge.stroke.is_some() {
                        if ui
                            .small_button("✕")
                            .on_hover_text("恢復預設連線顏色")
                            .clicked()
                        {
                            edge.stroke = None;
                            need_sync = true;
                        }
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
                        need_sync = true;
                    }
                });
            }

            if delete_edge {
                state.ir.edges.retain(|e| e.id != edge_id);
                self.selected_edge_id = None;
                need_sync = true;
            }
        }
        if let Some(from_id) = self.connecting_from.clone() {
            ui.separator();
            ui.horizontal(|ui| {
                let hint_color = if ui.visuals().dark_mode {
                    egui::Color32::YELLOW
                } else {
                    egui::Color32::from_rgb(217, 119, 6)
                };
                ui.colored_label(hint_color, format!("點擊目標節點的 🔗 (起點: {from_id})"));
                if ui.small_button("取消").clicked() {
                    self.connecting_from = None;
                }
            });
        }

        ui.separator();

        // 3. 下方繪圖畫布（支援容器大框框、跨容器連線、滾輪縮放與右下角懸浮縮放條）
        egui::Frame::canvas(ui.style()).show(ui, |ui| {
            let (canvas_rect, canvas_resp) =
                ui.allocate_exact_size(ui.available_size(), egui::Sense::click());
            if canvas_resp.clicked() {
                self.selected_node_id = None;
                self.selected_edge_id = None;
            }

            // 滑鼠停在畫布上時，上下滾動滾輪即時縮放（0.4x ~ 2.0x）
            if ui.rect_contains_pointer(canvas_rect) {
                let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll_y != 0.0 {
                    let factor = (scroll_y * 0.0015).exp();
                    self.zoom = (self.zoom * factor).clamp(0.4, 2.0);
                }
            }

            let painter = ui.painter_at(canvas_rect);
            let mut node_rects: HashMap<String, egui::Rect> = HashMap::new();
            let mut connect_target: Option<String> = None;

            draw_nodes_recursive(
                ui,
                &painter,
                &mut state.ir.nodes,
                canvas_rect.min,
                false,
                self.zoom,
                &mut self.selected_node_id,
                &mut self.selected_edge_id,
                &self.connecting_from,
                &mut connect_target,
                &mut node_rects,
            );

            let edge_layouts = crate::ir::IrEdge::compute_layouts(&state.ir.edges, &node_rects);
            let is_dark = ui.visuals().dark_mode;

            for edge in &state.ir.edges {
                let Some(layout) = edge_layouts.get(&edge.id) else {
                    continue;
                };

                let is_sel = self.selected_edge_id.as_deref() == Some(&edge.id);
                let color = if is_sel {
                    if is_dark {
                        egui::Color32::YELLOW
                    } else {
                        egui::Color32::from_rgb(217, 119, 6)
                    }
                } else if edge.animated {
                    if is_dark {
                        egui::Color32::from_rgb(100, 210, 255)
                    } else {
                        egui::Color32::from_rgb(2, 132, 199)
                    }
                } else if is_dark {
                    egui::Color32::LIGHT_BLUE
                } else {
                    egui::Color32::from_rgb(51, 65, 85)
                };

                if layout.is_curved {
                    painter.add(egui::epaint::QuadraticBezierShape::from_points_stroke(
                        [layout.start, layout.ctrl_pt, layout.end],
                        false,
                        egui::Color32::TRANSPARENT,
                        egui::Stroke::new(2.0, color),
                    ));
                } else {
                    painter.line_segment([layout.start, layout.end], egui::Stroke::new(2.0, color));
                }

                let (tan_from, tan_to) = if layout.is_curved {
                    (layout.ctrl_pt, layout.ctrl_pt)
                } else {
                    (layout.start, layout.end)
                };
                match edge.arrow {
                    ArrowType::Forward => draw_arrowhead(&painter, tan_from, layout.end, color),
                    ArrowType::Backward => draw_arrowhead(&painter, tan_to, layout.start, color),
                    ArrowType::Both => {
                        draw_arrowhead(&painter, tan_from, layout.end, color);
                        draw_arrowhead(&painter, tan_to, layout.start, color);
                    }
                    ArrowType::Line => {}
                }

                let badge_w = if edge.label.is_empty() { 26.0 } else { 68.0 };
                let badge_rect =
                    egui::Rect::from_center_size(layout.badge_mid, egui::vec2(badge_w, 20.0));
                if ui
                    .interact(
                        badge_rect,
                        egui::Id::NULL.with(&edge.id),
                        egui::Sense::click(),
                    )
                    .clicked()
                {
                    self.selected_edge_id = Some(edge.id.clone());
                    self.selected_node_id = None;
                }

                let badge_bg = if is_sel {
                    if is_dark {
                        egui::Color32::from_rgb(90, 80, 30)
                    } else {
                        egui::Color32::from_rgb(254, 243, 199)
                    }
                } else if is_dark {
                    egui::Color32::from_rgb(30, 34, 42)
                } else {
                    egui::Color32::from_rgb(226, 232, 240)
                };
                painter.rect_filled(badge_rect, 10.0, badge_bg);
                let text = if edge.label.is_empty() {
                    "•••"
                } else {
                    &edge.label
                };
                painter.text(
                    layout.badge_mid,
                    egui::Align2::CENTER_CENTER,
                    text,
                    egui::FontId::proportional(11.0),
                    color,
                );
            }

            if let Some(target_id) = connect_target {
                match &self.connecting_from {
                    None => self.connecting_from = Some(target_id),
                    Some(from_id) => {
                        if from_id != &target_id {
                            state.add_edge(from_id.clone(), target_id);
                        }
                        self.connecting_from = None;
                    }
                }
            }

            // 在畫布內部的最下方切出卡牌區，並渲染直立變數卡牌
            if !state.ir.config.vars.custom_vars.is_empty() {
                let dock_rect = egui::Rect::from_min_max(
                    egui::pos2(
                        canvas_rect.min.x + 10.0,
                        (canvas_rect.max.y - 95.0).max(canvas_rect.min.y), // 👈 原本是 178.0，改為 95.0
                    ),
                    egui::pos2(canvas_rect.max.x - 10.0, canvas_rect.max.y - 8.0),
                );

                let mut anchors = HashMap::new();
                let ref_counts: HashMap<String, usize> = state
                    .ir
                    .config
                    .vars
                    .custom_vars
                    .keys()
                    .map(|k| (k.clone(), state.ir.count_var_refs(k)))
                    .collect();
                ui.scope_builder(egui::UiBuilder::new().max_rect(dock_rect), |ui| {
                    anchors = crate::components::render_canvas_var_cards(
                        ui,
                        &mut state.ir.config.vars.custom_vars,
                        &ref_counts,
                        &mut need_sync,
                    );
                });

                crate::components::draw_var_dashed_links(
                    &painter,
                    is_dark,
                    &state.ir.config.vars.custom_vars,
                    &anchors,
                    &state.ir.nodes,
                    &node_rects,
                    &state.ir.edges,
                    &edge_layouts,
                );
            }
        });
        crate::components::render_add_var_popup(ui, &mut state.ir.config.vars, &mut need_sync);
        crate::components::add_obj_modal::render_add_obj_popup(ui, &mut state.ir, &mut need_sync);
        crate::components::import_modal::render_import_modal(ui, &mut state.ir, &mut need_sync);
        crate::components::rename_node_modal::render_rename_node_popup(
            ui,
            &mut state.ir,
            &mut self.selected_node_id,
            &mut need_sync,
        );
        if need_sync {
            state.sync_d2_code();
        }
    }
}

fn calc_node_logical_size(node: &IrNode) -> egui::Vec2 {
    let base_size = egui::vec2(168.0, 122.0);
    if !node.is_container {
        return base_size;
    }

    let pad_x = 18.0_f32;
    let pad_top = 38.0_f32;
    let pad_bottom = 18.0_f32;

    let mut max_w = 260.0_f32;
    let mut max_h = 180.0_f32;
    for c in &node.children {
        let child_size = calc_node_logical_size(c); // 👈 遞迴算出內層子容器的真實大小！
        max_w = max_w.max(c.offset.x.max(pad_x) + child_size.x + pad_x);
        max_h = max_h.max(c.offset.y.max(pad_top) + child_size.y + pad_bottom);
    }
    egui::vec2(max_w, max_h)
}

#[allow(clippy::too_many_arguments)]
fn draw_nodes_recursive(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    nodes: &mut [IrNode],
    parent_origin: egui::Pos2,
    is_child: bool,
    zoom: f32,
    selected_node_id: &mut Option<String>,
    selected_edge_id: &mut Option<String>,
    connecting_from: &Option<String>,
    connect_target: &mut Option<String>,
    node_rects: &mut HashMap<String, egui::Rect>,
) {
    let pad_x = 18.0_f32;
    let pad_top = 38.0_f32;

    for node in nodes.iter_mut() {
        if is_child {
            node.offset.x = node.offset.x.max(pad_x);
            node.offset.y = node.offset.y.max(pad_top);
        }

        let origin = parent_origin + node.offset * zoom;

        let logical_size = calc_node_logical_size(node);
        let rect = egui::Rect::from_min_size(origin, logical_size * zoom);
        node_rects.insert(node.id.clone(), rect);

        let is_dark = ui.visuals().dark_mode;
        let is_sel = selected_node_id.as_deref() == Some(&node.id);
        let is_conn = connecting_from.as_deref() == Some(&node.id);
        let border = if is_sel {
            if is_dark {
                egui::Color32::LIGHT_BLUE
            } else {
                egui::Color32::from_rgb(37, 99, 235)
            }
        } else if is_dark {
            egui::Color32::GRAY
        } else {
            egui::Color32::from_rgb(100, 116, 139)
        };

        let mut handle_node_interaction =
            |ui: &mut egui::Ui, rect: egui::Rect, node: &mut IrNode| {
                let resp = ui.interact(
                    rect,
                    egui::Id::NULL.with(&node.id),
                    egui::Sense::click_and_drag(),
                );
                if resp.clicked() || resp.dragged() {
                    *selected_node_id = Some(node.id.clone());
                    *selected_edge_id = None;
                }
                if resp.dragged() {
                    node.offset += resp.drag_delta() / zoom;
                    if is_child {
                        node.offset.x = node.offset.x.max(pad_x);
                        node.offset.y = node.offset.y.max(pad_top);
                    }
                }
                resp
            };

        if node.is_container {
            handle_node_interaction(ui, rect, node);
            let bg = if is_conn {
                if is_dark {
                    egui::Color32::from_rgba_unmultiplied(80, 100, 140, 60)
                } else {
                    egui::Color32::from_rgba_unmultiplied(59, 130, 246, 35)
                }
            } else if is_dark {
                egui::Color32::from_rgba_unmultiplied(55, 65, 85, 45)
            } else {
                egui::Color32::from_rgba_unmultiplied(203, 213, 225, 90)
            };

            painter.rect(
                rect,
                8.0 * zoom,
                bg,
                egui::Stroke::new(if is_sel { 2.0 } else { 1.5 }, border),
                egui::StrokeKind::Inside,
            );

            let header_rect =
                egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 30.0 * zoom));
            let mut header_ui =
                ui.new_child(egui::UiBuilder::new().max_rect(header_rect.shrink(4.0 * zoom)));
            header_ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("📦 {}", node.label))
                        .strong()
                        .size(13.5 * zoom),
                );
                ui.label(
                    egui::RichText::new(format!("({})", node.shape.as_d2()))
                        .weak()
                        .size(11.0 * zoom),
                );

                if ui.small_button("🔗").clicked() {
                    *connect_target = Some(node.id.clone());
                }
            });

            draw_nodes_recursive(
                ui,
                painter,
                &mut node.children,
                rect.min,
                true,
                zoom,
                selected_node_id,
                selected_edge_id,
                connecting_from,
                connect_target,
                node_rects,
            );
        } else {
            handle_node_interaction(ui, rect, node);
            let bg = if is_conn {
                if is_dark {
                    egui::Color32::from_rgb(80, 100, 140)
                } else {
                    egui::Color32::from_rgb(191, 219, 254)
                }
            } else if is_sel {
                if is_dark {
                    egui::Color32::from_rgb(55, 65, 80)
                } else {
                    egui::Color32::from_rgb(219, 234, 254)
                }
            } else if is_dark {
                egui::Color32::from_rgb(40, 44, 52)
            } else {
                egui::Color32::from_rgb(241, 245, 249)
            };

            let divider_color = if is_dark {
                egui::Color32::from_rgb(75, 85, 99)
            } else {
                egui::Color32::from_rgb(203, 213, 225)
            };

            painter.rect(
                rect,
                6.0 * zoom,
                bg,
                egui::Stroke::new(if is_sel { 2.0 } else { 1.2 }, border),
                egui::StrokeKind::Inside,
            );

            painter.text(
                egui::pos2(rect.center().x, rect.top() + 8.0 * zoom),
                egui::Align2::CENTER_CENTER,
                "•••",
                egui::FontId::proportional(10.0 * zoom),
                divider_color,
            );

            let title_rect = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 8.0 * zoom, rect.top() + 15.0 * zoom),
                egui::vec2((rect.width() - 16.0 * zoom).max(10.0), 22.0 * zoom),
            );
            let mut title_ui = ui.new_child(egui::UiBuilder::new().max_rect(title_rect));
            title_ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&node.label).strong().size(14.0 * zoom));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("🔗").clicked() {
                        *connect_target = Some(node.id.clone());
                    }
                });
            });

            let sep_y = rect.top() + 40.0 * zoom;
            let mut attr_lines: Vec<String> = Vec::with_capacity(4);
            attr_lines.push(format!("shape: {}", node.shape.as_d2()));
            if let (Some(w), Some(h)) = (node.width, node.height) {
                attr_lines.push(format!("size: {w} × {h}"));
            } else if let Some(w) = node.width {
                attr_lines.push(format!("width: {w}"));
            } else if let Some(h) = node.height {
                attr_lines.push(format!("height: {h}"));
            }
            if let Some(fill) = &node.fill_color {
                attr_lines.push(format!("fill: {fill}"));
            }
            if node.icon_url.as_ref().is_some_and(|u| !u.is_empty()) {
                attr_lines.push("icon: linked".to_string());
            }

            let attr_color = if is_dark {
                egui::Color32::from_rgb(156, 163, 175)
            } else {
                egui::Color32::from_rgb(71, 85, 105)
            };

            for (i, line) in attr_lines.iter().take(4).enumerate() {
                let line_y = sep_y + (13.0 + i as f32 * 17.0) * zoom;
                painter.text(
                    egui::pos2(rect.left() + 10.0 * zoom, line_y),
                    egui::Align2::LEFT_CENTER,
                    line,
                    egui::FontId::monospace(11.0 * zoom),
                    attr_color,
                );
            }
        }
    }
}

fn draw_arrowhead(
    painter: &egui::Painter,
    from: egui::Pos2,
    tip: egui::Pos2,
    color: egui::Color32,
) {
    let dir = (tip - from).normalized();
    if dir.length_sq() < 1e-4 {
        return;
    }
    let perp = egui::vec2(-dir.y, dir.x);
    let p1 = tip - dir * 11.0 + perp * 5.5;
    let p2 = tip - dir * 11.0 - perp * 5.5;
    painter.add(egui::Shape::convex_polygon(
        vec![tip, p1, p2],
        color,
        egui::Stroke::NONE,
    ));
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
