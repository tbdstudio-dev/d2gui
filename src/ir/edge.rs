use eframe::egui;
use std::collections::HashMap;

/// 計算完成後的單條連線畫布幾何佈局（直線或貝茲弧線）
#[derive(Clone, Debug)]
pub struct EdgeLayout {
    pub start: egui::Pos2,
    pub end: egui::Pos2,
    pub ctrl_pt: egui::Pos2,
    pub badge_mid: egui::Pos2,
    pub is_curved: bool,
}

/// IR 連線
#[derive(Clone, Debug)]
pub struct IrEdge {
    pub id: String,
    pub from: String, // 支援點號路徑如 "vpc.server"
    pub to: String,
    pub label: String,
    pub arrow: ArrowType,
    pub animated: bool, // 對應 style.animated: true
    pub stroke: Option<String>,
    pub stroke_width: Option<String>,
}
impl IrEdge {
    /// 批量計算所有連線的畫布座標，自動將相同節點對的多條平行連線展開為互不重疊的貝茲弧線
    pub fn compute_layouts(
        edges: &[IrEdge],
        node_rects: &HashMap<String, egui::Rect>,
    ) -> HashMap<String, EdgeLayout> {
        // 1. 統計每對無向節點 (min_id, max_id) 之間的平行連線總數
        let mut pair_totals: HashMap<(String, String), usize> = HashMap::new();
        for edge in edges {
            let key = Self::pair_key(&edge.from, &edge.to);
            *pair_totals.entry(key).or_insert(0) += 1;
        }

        let mut pair_seen: HashMap<(String, String), usize> = HashMap::new();
        let mut layouts = HashMap::with_capacity(edges.len());

        // 2. 逐條計算起點、終點、控制點與標籤中點
        for edge in edges {
            let (Some(&from_rect), Some(&to_rect)) =
                (node_rects.get(&edge.from), node_rects.get(&edge.to))
            else {
                continue;
            };

            let key = Self::pair_key(&edge.from, &edge.to);
            let total = pair_totals[&key];
            let idx = *pair_seen.entry(key).and_modify(|c| *c += 1).or_insert(0);

            // 基準法線方向（統一以字典序較小節點為起點，確保 a->b 與 b->a 往相反兩側彎開）
            let (base_a, base_b) = if edge.from <= edge.to {
                (from_rect.center(), to_rect.center())
            } else {
                (to_rect.center(), from_rect.center())
            };
            let dir = (base_b - base_a).normalized();
            let perp = egui::vec2(-dir.y, dir.x);

            let spread = 36.0;
            let curve_offset = if total <= 1 {
                0.0
            } else {
                (idx as f32 - (total - 1) as f32 * 0.5) * spread
            };

            let raw_mid = from_rect.center().lerp(to_rect.center(), 0.5);
            let ctrl_pt = raw_mid + perp * (curve_offset * 2.0);
            let badge_mid = raw_mid + perp * curve_offset;
            let is_curved = curve_offset.abs() >= 0.1;

            let start = intersect_rect_border(from_rect, ctrl_pt);
            let end = intersect_rect_border(to_rect, ctrl_pt);

            layouts.insert(
                edge.id.clone(),
                EdgeLayout {
                    start,
                    end,
                    ctrl_pt,
                    badge_mid,
                    is_curved,
                },
            );
        }

        layouts
    }

    fn pair_key(a: &str, b: &str) -> (String, String) {
        if a <= b {
            (a.to_string(), b.to_string())
        } else {
            (b.to_string(), a.to_string())
        }
    }

    /// 純粹將單條連線序列化為 D2 語法（接收解析後的完整路徑）
    pub fn to_d2_code(&self, from_path: &str, to_path: &str) -> String {
        let header = if self.label.trim().is_empty() {
            format!("{} {} {}", from_path, self.arrow.as_d2(), to_path)
        } else {
            format!(
                "{} {} {}: \"{}\"",
                from_path,
                self.arrow.as_d2(),
                to_path,
                self.label
            )
        };

        let mut styles = Vec::new();
        if self.animated {
            styles.push("style.animated: true".to_string());
        }
        if let Some(color) = &self.stroke {
            styles.push(format!("style.stroke: \"{color}\""));
        }
        if let Some(width) = &self.stroke_width {
            styles.push(format!("style.stroke-width: {width}"));
        }

        if styles.is_empty() {
            header
        } else {
            let body = styles
                .into_iter()
                .map(|s| format!("  {s}"))
                .collect::<Vec<_>>()
                .join("\n");
            format!("{header} {{\n{body}\n}}")
        }
    }
}

fn intersect_rect_border(rect: egui::Rect, target: egui::Pos2) -> egui::Pos2 {
    let center = rect.center();
    let delta = target - center;
    if delta.length_sq() < 1e-4 {
        return center;
    }
    let half = rect.size() * 0.5;
    let scale_x = if delta.x.abs() > 1e-4 {
        half.x / delta.x.abs()
    } else {
        f32::INFINITY
    };
    let scale_y = if delta.y.abs() > 1e-4 {
        half.y / delta.y.abs()
    } else {
        f32::INFINITY
    };
    center + delta * scale_x.min(scale_y)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Right,
    Down,
    Left,
    Up,
}

impl Direction {
    pub const ALL: &'static [Direction] = &[
        Direction::Right,
        Direction::Down,
        Direction::Left,
        Direction::Up,
    ];
    pub fn as_d2(&self) -> &'static str {
        match self {
            Direction::Right => "right",
            Direction::Down => "down",
            Direction::Left => "left",
            Direction::Up => "up",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Direction::Right => "➡ 向右 (right)",
            Direction::Down => "⬇ 向下 (down)",
            Direction::Left => "⬅ 向左 (left)",
            Direction::Up => "⬆ 向上 (up)",
        }
    }
}

/// 連線箭頭類型
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrowType {
    Forward,  // ->
    Backward, // <-
    Both,     // <->
    Line,     // --
}

impl ArrowType {
    pub const ALL: &'static [ArrowType] = &[
        ArrowType::Forward,
        ArrowType::Backward,
        ArrowType::Both,
        ArrowType::Line,
    ];

    pub fn as_d2(&self) -> &'static str {
        match self {
            ArrowType::Forward => "->",
            ArrowType::Backward => "<-",
            ArrowType::Both => "<->",
            ArrowType::Line => "--",
        }
    }
}
