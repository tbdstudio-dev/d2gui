use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShapeStyle {
    pub fill: Option<String>,
    pub stroke: Option<String>,
    pub stroke_width: Option<u8>,
    pub stroke_dash: Option<u8>,
    pub border_radius: Option<u8>,
    pub shadow: bool,
    pub three_d: bool, // 對應 D2 `style.3d` (僅限 rectangle / square)
}

impl ShapeStyle {
    pub fn is_empty(&self) -> bool {
        self.fill.is_none()
            && self.stroke.is_none()
            && self.stroke_width.is_none()
            && self.stroke_dash.is_none()
            && self.border_radius.is_none()
            && !self.shadow
            && !self.three_d
    }

    /// 依據形狀類型自動關閉不支援的屬性（例如 `3d` 僅限 rectangle / square）
    pub fn sanitize_for_kind(&mut self, kind: &super::BasicShapeKind) {
        let is_rect_or_sq = matches!(
            kind,
            super::BasicShapeKind::Rectangle | super::BasicShapeKind::Square
        );
        if !is_rect_or_sq {
            self.three_d = false;
        }
    }

    pub fn write_d2_fields(&self, f: &mut fmt::Formatter<'_>, indent: &str) -> fmt::Result {
        if let Some(ref fill) = self.fill {
            writeln!(f, "{indent}style.fill: {fill:?}")?;
        }
        if let Some(ref stroke) = self.stroke {
            writeln!(f, "{indent}style.stroke: {stroke:?}")?;
        }
        if let Some(w) = self.stroke_width {
            writeln!(f, "{indent}style.stroke-width: {w}")?;
        }
        if let Some(dash) = self.stroke_dash {
            writeln!(f, "{indent}style.stroke-dash: {dash}")?;
        }
        if let Some(radius) = self.border_radius {
            writeln!(f, "{indent}style.border-radius: {radius}")?;
        }
        if self.shadow {
            writeln!(f, "{indent}style.shadow: true")?;
        }
        if self.three_d {
            writeln!(f, "{indent}style.3d: true")?;
        }
        Ok(())
    }
}
