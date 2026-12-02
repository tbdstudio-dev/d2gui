pub mod code_view;
pub mod diagram_editor;
pub mod preview;

use crate::ir::{ArrowType, D2Ir, D2Shape, IrEdge, IrNode};
use eframe::egui;

pub struct EditorState {
    pub ir: D2Ir,
    pub d2_code: String,
    pub next_id: usize,
}

impl Default for EditorState {
    fn default() -> Self {
        let ir = D2Ir::default();
        let d2_code = ir.to_d2_code();
        Self {
            ir,
            d2_code,
            next_id: 1,
        }
    }
}

impl EditorState {
    pub fn sync_d2_code(&mut self) {
        self.d2_code = self.ir.to_d2_code();
    }

    pub fn add_node(&mut self, shape: D2Shape) {
        let id = format!("node_{}", self.next_id);
        let label = format!("Node {}", self.next_id);
        self.next_id += 1;

        self.ir.nodes.push(IrNode {
            id,
            label,
            shape,
            fill_color: None,
            children: Vec::new(),
            offset: egui::vec2(70.0 + (self.next_id as f32 * 25.0), 110.0),
            ..Default::default()
        });
        self.sync_d2_code();
    }

    pub fn add_edge(&mut self, from: String, to: String) {
        let id = format!("edge_{}", self.next_id);
        self.next_id += 1;

        self.ir.edges.push(IrEdge {
            id,
            from,
            to,
            label: String::new(),
            arrow: ArrowType::Forward,
            animated: false, // 預設開啟流動動畫，視覺效果最直覺
            stroke: None,
            stroke_width: None,
        });
        self.sync_d2_code();
    }
}

pub trait EditorWindow {
    fn title(&self) -> &'static str;
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut EditorState);
}
