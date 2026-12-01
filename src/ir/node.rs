use crate::ir::D2Shape;
use eframe::egui;

/// IR 節點（支援無限多層 children 巢狀容器）
#[derive(Clone, Debug)]
pub struct IrNode {
    pub id: String,
    pub label: String,
    pub shape: D2Shape,
    pub icon_url: Option<String>,
    pub is_container: bool, // 勾選後在畫布上展開為可容納子節點的大框框
    pub fill_color: Option<String>,
    pub font_color: Option<String>,
    pub children: Vec<IrNode>,
    pub offset: egui::Vec2, // 若在容器內，則為相對於父容器左上角的局部座標
    pub width: Option<u32>,
    pub height: Option<u32>,
}

impl Default for IrNode {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            shape: D2Shape::Rectangle,
            icon_url: None,
            is_container: false,
            fill_color: None,
            font_color: None,
            children: Vec::new(),
            offset: egui::Vec2::ZERO,
            ..Default::default()
        }
    }
}

impl IrNode {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        shape: D2Shape,
        icon_url: Option<String>,
        x: f32,
        y: f32,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            shape,
            icon_url: icon_url,
            is_container: false,
            fill_color: None,
            font_color: None,
            children: Vec::new(),
            offset: egui::vec2(x, y), // 👈 修正：確實套用傳入的 (x, y) 座標
            width: None,
            height: None,
        }
    }

    /// 單一節點（含遞迴子節點）的標準 D2 程式碼生成
    pub fn to_d2_code(&self, indent: usize) -> String {
        let pad = "  ".repeat(indent);
        let mut props = Vec::new();

        if self.shape != D2Shape::Rectangle {
            props.push(format!("shape: {}", self.shape.as_d2()));
        }
        if let Some(fill) = &self.fill_color {
            props.push(format!("style.fill: \"{fill}\""));
        }
        if let Some(font) = &self.font_color {
            props.push(format!("style.font-color: \"{}\"", font));
        }
        if let Some(icon) = &self.icon_url {
            props.push(format!("icon: \"{}\"", icon));
        }
        if let Some(width) = &self.width {
            props.push(format!("width: {}", width));
        }
        if let Some(height) = &self.height {
            props.push(format!("height: {}", height));
        }
        if !props.is_empty() || !self.children.is_empty() {
            let mut lines = vec![format!("{pad}{}: \"{}\" {{", self.id, self.label)];
            for p in props {
                lines.push(format!("{pad}  {p}"));
            }
            for child in &self.children {
                lines.push(child.to_d2_code(indent + 1));
            }
            lines.push(format!("{pad}}}"));
            lines.join("\n")
        } else {
            format!("{pad}{}: \"{}\"", self.id, self.label)
        }
    }
}
