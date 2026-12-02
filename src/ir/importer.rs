use crate::ir::vars::{CustomVar, D2Vars, LayoutEngine};
use crate::ir::{ArrowType, D2Ir, D2Shape, IrEdge, IrNode};
use eframe::egui;
use serde::Deserialize;
use std::collections::BTreeMap;
#[derive(Deserialize)]
pub struct ParsedD2Response {
    pub ok: bool,
    pub error: Option<String>,
    #[serde(default)]
    pub shapes: Vec<RawD2Shape>,
    #[serde(default)]
    pub connections: Vec<RawD2Connection>,
}

#[derive(Deserialize)]
pub struct RawD2Shape {
    pub id: String,
    pub label: String,
    pub shape: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub fill: Option<String>,
    pub font_color: Option<String>,
    pub icon: Option<String>,
}

#[derive(Deserialize)]
pub struct RawD2Connection {
    pub src: String,
    pub dst: String,
    pub label: String,
    pub src_arrow: String,
    pub dst_arrow: String,
    pub animated: bool,
    pub stroke: Option<String>,
    pub stroke_width: Option<String>,
}

impl D2Ir {
    /// 純 Rust 解析器：將 JS 橋接回傳的結構化 JSON 轉為完整的巢狀 D2Ir 樹
    pub fn from_compiled_json(json_str: &str, d2_source: &str) -> Result<Self, String> {
        tracing::info!(json_str);
        let resp: ParsedD2Response =
            serde_json::from_str(json_str).map_err(|e| format!("JSON 解析失敗: {e}"))?;
        tracing::info!("parse finsh");
        if !resp.ok {
            return Err(resp.error.unwrap_or_else(|| "D2 語法編譯錯誤".into()));
        }

        let mut ir = D2Ir::default();

        // 1. 依路徑深度由淺到深排序（確保父容器比子節點先建立）
        let mut shapes = resp.shapes;
        shapes.sort_by_key(|s| s.id.matches('.').count());

        for (idx, s) in shapes.into_iter().enumerate() {
            let short_id = s.id.rsplit('.').next().unwrap_or(&s.id).to_string();
            // 給每個匯入節點一個錯開的初始畫布位置，避免全部疊在 (0, 0)
            let default_offset = egui::vec2(
                80.0 + (idx % 4) as f32 * 180.0,
                80.0 + (idx / 4) as f32 * 110.0,
            );

            let node = IrNode {
                id: short_id,
                label: s.label,
                shape: map_d2_shape(&s.shape),
                is_container: false,
                offset: default_offset,
                fill_color: None, // 不被 D2 預設主題色污染
                font_color: None,
                icon_url: s.icon,
                width: None,
                height: None,
                children: Vec::new(),
            };

            if let Some((parent_path, _)) = s.id.rsplit_once('.') {
                let parent_short_id = parent_path.rsplit('.').next().unwrap_or(parent_path);
                if !ir.update_node(parent_short_id, |p| {
                    p.is_container = true; // 👈 只要有子節點，自動把父節點標記為容器！
                    p.children.push(node.clone());
                }) {
                    ir.nodes.push(node);
                }
            } else {
                ir.nodes.push(node);
            }
        }

        // 2. 轉換連線
        for (idx, c) in resp.connections.into_iter().enumerate() {
            let from_id = c.src.rsplit('.').next().unwrap_or(&c.src).to_string();
            let to_id = c.dst.rsplit('.').next().unwrap_or(&c.dst).to_string();
            let arrow = match (c.src_arrow.as_str(), c.dst_arrow.as_str()) {
                ("none", "none") => ArrowType::Line,
                ("none", _) => ArrowType::Forward,
                (_, "none") => ArrowType::Backward,
                _ => ArrowType::Both,
            };

            ir.edges.push(IrEdge {
                id: format!("edge_{idx}"),
                from: from_id,
                to: to_id,
                label: c.label,
                arrow,
                animated: c.animated,
                stroke: c.stroke,
                stroke_width: c.stroke_width,
            });
        }

        let d2vars = extract_vars_from_d2(d2_source);
        restore_var_placeholders(&mut ir, d2_source, &d2vars.custom_vars.clone());
        ir.config.vars = d2vars;
        apply_explicit_props_from_d2(&mut ir, d2_source);
        Ok(ir)
    }
}

fn map_d2_shape(s: &str) -> D2Shape {
    match s.to_lowercase().as_str() {
        "cylinder" => D2Shape::Cylinder,
        "cloud" => D2Shape::Cloud,
        "diamond" => D2Shape::Diamond,
        "hexagon" => D2Shape::Hexagon,
        "circle" => D2Shape::Circle,
        "oval" => D2Shape::Oval,
        "person" => D2Shape::Person,
        "queue" => D2Shape::Queue,
        "package" => D2Shape::Package,
        "page" => D2Shape::Page,
        "image" => D2Shape::Image,
        _ => D2Shape::Rectangle,
    }
}

/// 1. 從原始 .d2 文本萃取 `vars: { ... }` 區塊內的鍵值對
pub fn extract_vars_from_d2(d2_source: &str) -> D2Vars {
    let mut vars = Vec::new();
    let mut in_vars_block = false;
    let mut in_d2_config = false;
    let mut brace_depth = 0;
    let mut d2config = crate::ir::vars::D2Config::default();

    for line in d2_source.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        if !in_vars_block {
            if trimmed.starts_with("vars:") && trimmed.contains('{') {
                in_vars_block = true;
                brace_depth =
                    trimmed.matches('{').count() as i32 - trimmed.matches('}').count() as i32;
            }
            continue;
        }

        // 偵測進入 d2-config 子區塊
        if !in_d2_config && trimmed.starts_with("d2-config:") && trimmed.contains('{') {
            in_d2_config = true;
            brace_depth +=
                trimmed.matches('{').count() as i32 - trimmed.matches('}').count() as i32;
            continue;
        }

        brace_depth += trimmed.matches('{').count() as i32;
        brace_depth -= trimmed.matches('}').count() as i32;

        if brace_depth <= 0 {
            break;
        }
        if brace_depth == 1 {
            in_d2_config = false;
            if trimmed == "}" {
                continue;
            }
        }

        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim().to_string();
            let val = v.trim().trim_matches('"').trim_matches('\'').to_string();
            if key.is_empty() {
                continue;
            }

            if in_d2_config {
                match key.as_str() {
                    "sketch" => d2config.sketch = val == "true",
                    "theme-id" => d2config.theme_id = val.parse::<i32>().ok(),
                    "layout-engine" => d2config.layout_engine = Some(LayoutEngine::parse(&val)),
                    _ => {}
                }
            } else {
                vars.push((key, val));
            }
        }
    }

    let mut bt: BTreeMap<String, CustomVar> = BTreeMap::new();
    for (key, value) in vars {
        bt.insert(
            key,
            CustomVar {
                value,
                enabled: true,
                show_links: true,
            },
        );
    }

    D2Vars {
        d2_config: d2config,
        custom_vars: bt,
    }
}

/// 2. 若原始 .d2 有使用 `${key}`，將編譯後展開的值還原回 `${key}` 佔位符
pub fn restore_var_placeholders(
    ir: &mut D2Ir,
    d2_source: &str,
    vars: &BTreeMap<String, CustomVar>,
) {
    for (key, val) in vars {
        if val.value.is_empty() {
            continue;
        }
        let placeholder = format!("${{{key}}}");
        // 只有當原始碼確實有用到 `${key}` 時才做反向還原，避免誤傷普通文字
        if !d2_source.contains(&placeholder) {
            continue;
        }

        fn restore_in_nodes(nodes: &mut [IrNode], val: &str, placeholder: &str) {
            for n in nodes {
                n.label = n.label.replace(val, placeholder);
                restore_in_nodes(&mut n.children, val, placeholder);
            }
        }

        restore_in_nodes(&mut ir.nodes, &val.value, &placeholder);
        for e in &mut ir.edges {
            e.label = e.label.replace(&val.value, &placeholder);
        }
    }
}

/// 從原始 .d2 文本精準還原顯式 width、height、color 與連線箭頭/樣式屬性
pub fn apply_explicit_props_from_d2(ir: &mut D2Ir, d2_source: &str) {
    let mut scope: Vec<String> = Vec::new();
    let mut active_edge_idx: Option<usize> = None;

    for raw_line in d2_source.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        // 支援同一行內用分號分隔的屬性（例如：{ style.stroke: "#fff"; style.animated: true }）
        let line_no_open = trimmed.trim_end_matches('{').trim();
        let has_open_brace = trimmed.ends_with('{');
        let has_close_brace = trimmed == "}" || trimmed.starts_with('}');

        // 1. 偵測連線定義（<->, ->, <-, --）
        if let Some((from_id, to_id, arrow)) = parse_edge_header(line_no_open) {
            let found_idx = ir
                .edges
                .iter()
                .position(|e| e.from == from_id && e.to == to_id);
            if let Some(idx) = found_idx {
                ir.edges[idx].arrow = arrow;
                if has_open_brace {
                    active_edge_idx = Some(idx);
                }
            }
            if has_open_brace && active_edge_idx.is_none() {
                scope.push("__edge__".to_string());
            }
            continue;
        }

        // 2. 處理當前連線大括號內的樣式屬性（支援單行分號或多行寫法）
        if let Some(e_idx) = active_edge_idx {
            let content = trimmed.trim_start_matches('{').trim_end_matches('}').trim();
            for part in content.split(';') {
                let p = part.trim();
                if let Some((k, v)) = p.split_once(':') {
                    let key = k.trim();
                    let val = v.trim().trim_matches('"').trim_matches('\'');
                    match key {
                        "style.stroke" => ir.edges[e_idx].stroke = Some(val.to_string()),
                        "style.stroke-width" => {
                            ir.edges[e_idx].stroke_width = Some(val.to_string())
                        }
                        "style.animated" => ir.edges[e_idx].animated = val == "true",
                        _ => {}
                    }
                }
            }
            if trimmed.contains('}') {
                active_edge_idx = None;
            }
            continue;
        }

        // 3. 處理節點或容器開頭（例如 `vpc: "AWS" {` 或 `web {`）
        if has_open_brace {
            let header = line_no_open.split(':').next().unwrap_or("").trim();
            let short_id = header.rsplit('.').next().unwrap_or(header).to_string();
            scope.push(short_id);
            continue;
        }

        // 4. 處理大括號結束
        if has_close_brace {
            scope.pop();
            continue;
        }

        // 5. 忽略 vars 與 d2-config 區塊（已由 extract_vars_from_d2 處理）
        if scope.iter().any(|s| s == "vars" || s == "d2-config") {
            continue;
        }

        // 6. 處理節點顯式屬性（支援容器內 `width: 200` 或點號寫法 `web.width: 200`）
        if let Some((k, v)) = trimmed.split_once(':') {
            let left = k.trim();
            let val = v.trim().trim_matches('"').trim_matches('\'');

            let (target_node_id, prop_name) = if let Some((node_path, prop)) = left.rsplit_once('.')
            {
                if prop == "fill" || prop == "font-color" {
                    // 處理 `style.fill` 或 `web.style.fill`
                    if let Some((before_style, _)) = node_path.rsplit_once('.') {
                        let nid = before_style.rsplit('.').next().unwrap_or(before_style);
                        (Some(nid.to_string()), format!("style.{prop}"))
                    } else {
                        (scope.last().cloned(), left.to_string())
                    }
                } else {
                    let nid = node_path.rsplit('.').next().unwrap_or(node_path);
                    (Some(nid.to_string()), prop.to_string())
                }
            } else {
                (scope.last().cloned(), left.to_string())
            };

            if let Some(nid) = target_node_id {
                ir.update_node(&nid, |node| match prop_name.as_str() {
                    "shape" => node.shape = map_d2_shape(val),
                    "width" => node.width = val.parse::<u32>().ok(),
                    "height" => node.height = val.parse::<u32>().ok(),
                    "style.fill" => node.fill_color = Some(val.to_string()),
                    "style.font-color" => node.font_color = Some(val.to_string()),
                    "icon" => node.icon_url = Some(val.to_string()), // 👈 順手還原顯式 icon URL！
                    _ => {}
                });
            }
        }
    }
}

/// 拆解連線標題（支援 `<->`、`->`、`<-`、`--`）
fn parse_edge_header(line: &str) -> Option<(String, String, ArrowType)> {
    let head = line.split(':').next()?.trim();
    let ops = [
        ("<->", ArrowType::Both),
        ("->", ArrowType::Forward),
        ("<-", ArrowType::Backward),
        ("--", ArrowType::Line),
    ];
    for (op, arrow) in ops {
        if let Some((lhs, rhs)) = head.split_once(op) {
            let from_id = lhs.trim().rsplit('.').next()?.trim().to_string();
            let to_id = rhs.trim().rsplit('.').next()?.trim().to_string();
            if !from_id.is_empty() && !to_id.is_empty() {
                return Some((from_id, to_id, arrow));
            }
        }
    }
    None
}
