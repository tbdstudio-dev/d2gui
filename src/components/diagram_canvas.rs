use crate::ir::ArrowType;
use crate::ir::IrNode;
use crate::windows::EditorState;
use eframe::egui;
use std::collections::HashMap;
// 依你實際模組路徑引入 EditorState、draw_nodes_recursive、draw_arrowhead

#[derive(Default)]
pub struct DiagramCanvas {
    pub need_sync: bool,
}

/// 打包畫布互動所需的外部狀態借用，避免 show() 參數列過長
pub struct CanvasContext<'a> {
    pub state: &'a mut EditorState,
    pub zoom: &'a mut f32,
    pub pan_offset: &'a mut egui::Vec2,
    pub selected_node_id: &'a mut Option<String>,
    pub selected_edge_id: &'a mut Option<String>,
    pub connecting_from: &'a mut Option<String>,
}

impl DiagramCanvas {
    pub fn show(ui: &mut egui::Ui, ctx: CanvasContext<'_>) -> Self {
        let mut res = Self::default();
        let CanvasContext {
            state,
            zoom,
            pan_offset,
            selected_node_id,
            selected_edge_id,
            connecting_from,
        } = ctx;

        egui::Frame::canvas(ui.style()).show(ui, |ui| {
            // 1. 同時感應點擊與拖曳
            let (canvas_rect, canvas_resp) =
                ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());

            // 2. 呼叫獨立函式處理：點擊取消選取、左/中鍵拖曳平移、滾輪縮放
            let origin = Self::handle_canvas_pan_and_zoom(
                ui,
                canvas_rect,
                &canvas_resp,
                zoom,
                pan_offset,
                selected_node_id,
                selected_edge_id,
            );

            let painter = ui.painter_at(canvas_rect);
            let mut node_rects: HashMap<String, egui::Rect> = HashMap::new();
            let mut connect_target: Option<String> = None;

            // 3. 這裡把原本的 canvas_rect.min 改成剛剛算出的 origin！
            Self::draw_nodes_recursive(
                ui,
                &painter,
                &mut state.ir.nodes,
                origin,
                false,
                *zoom,
                selected_node_id,
                selected_edge_id,
                connecting_from,
                &mut connect_target,
                &mut node_rects,
            );

            let edge_layouts = crate::ir::IrEdge::compute_layouts(&state.ir.edges, &node_rects);
            let is_dark = ui.visuals().dark_mode;

            for edge in &state.ir.edges {
                let Some(layout) = edge_layouts.get(&edge.id) else {
                    continue;
                };

                let is_sel = selected_edge_id.as_deref() == Some(&edge.id);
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
                    ArrowType::Forward => {
                        Self::draw_arrowhead(&painter, tan_from, layout.end, color)
                    }
                    ArrowType::Backward => {
                        Self::draw_arrowhead(&painter, tan_to, layout.start, color)
                    }
                    ArrowType::Both => {
                        Self::draw_arrowhead(&painter, tan_from, layout.end, color);
                        Self::draw_arrowhead(&painter, tan_to, layout.start, color);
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
                    *selected_edge_id = Some(edge.id.clone());
                    *selected_node_id = None;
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
                match connecting_from {
                    None => *connecting_from = Some(target_id),
                    Some(from_id) => {
                        if from_id != &target_id {
                            state.add_edge(from_id.clone(), target_id);
                            res.need_sync = true;
                        }
                        *connecting_from = None;
                    }
                }
            }

            // 在畫布內部的最下方切出卡牌區，並渲染直立變數卡牌
            if !state.ir.config.vars.custom_vars.is_empty() {
                let dock_rect = egui::Rect::from_min_max(
                    egui::pos2(
                        canvas_rect.min.x + 10.0,
                        (canvas_rect.max.y - 95.0).max(canvas_rect.min.y),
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
                        &mut res.need_sync,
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

        res
    }

    /// 處理畫布空白處拖曳平移（左鍵 / 中鍵）與滾輪縮放，回傳加上偏移量後的畫布原點座標
    fn handle_canvas_pan_and_zoom(
        ui: &mut egui::Ui,
        canvas_rect: egui::Rect,
        canvas_resp: &egui::Response,
        zoom: &mut f32,
        pan_offset: &mut egui::Vec2,
        selected_node_id: &mut Option<String>,
        selected_edge_id: &mut Option<String>,
    ) -> egui::Pos2 {
        // 1. 點擊畫布空白處取消選取
        if canvas_resp.clicked() {
            *selected_node_id = None;
            *selected_edge_id = None;
        }

        // 2. 左鍵（或中鍵）按住畫布空白處拖曳時平移畫布，並限制邊界
        if canvas_resp.dragged_by(egui::PointerButton::Primary)
            || canvas_resp.dragged_by(egui::PointerButton::Middle)
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            *pan_offset += canvas_resp.drag_delta();

            let max_bound = 2000.0 * (*zoom);
            pan_offset.x = pan_offset.x.clamp(-max_bound, max_bound);
            pan_offset.y = pan_offset.y.clamp(-max_bound, max_bound);
        }

        // 3. 滑鼠停在畫布上時，上下滾動滾輪即時縮放（0.4x ~ 2.0x）
        if ui.rect_contains_pointer(canvas_rect) {
            let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll_y != 0.0 {
                let factor = (scroll_y * 0.0015).exp();
                *zoom = (*zoom * factor).clamp(0.4, 2.0);
            }
        }

        // 回傳加上平移偏移量後的畫布起點
        canvas_rect.min + *pan_offset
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

            let logical_size = Self::calc_node_logical_size(node);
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

                Self::draw_nodes_recursive(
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
            let child_size = Self::calc_node_logical_size(c); // 👈 遞迴算出內層子容器的真實大小！
            max_w = max_w.max(c.offset.x.max(pad_x) + child_size.x + pad_x);
            max_h = max_h.max(c.offset.y.max(pad_top) + child_size.y + pad_bottom);
        }
        egui::vec2(max_w, max_h)
    }
}
