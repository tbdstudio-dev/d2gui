use super::{EditorState, EditorWindow};
use eframe::egui;

#[derive(Default)]
pub struct CodeWindow;

impl EditorWindow for CodeWindow {
    fn title(&self) -> &'static str {
        "📄 D2 原始碼"
    }

    fn ui(&mut self, ui: &mut egui::Ui, state: &mut EditorState) {
        ui.add(
            egui::TextEdit::multiline(&mut state.d2_code)
                .font(egui::TextStyle::Monospace)
                .desired_width(f32::INFINITY),
        );
    }
}
