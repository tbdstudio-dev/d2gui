use eframe::egui;

pub struct KeyboardHandler;

impl KeyboardHandler {
    /// 檢查是否按下刪除鍵（Delete / Backspace），並自動排除輸入框打字中
    pub fn is_delete_pressed(ui: &egui::Ui) -> bool {
        !ui.ctx().egui_wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace))
    }

    /// 檢查是否按下取消鍵（Escape），並自動排除輸入框打字中
    pub fn is_escape_pressed(ui: &egui::Ui) -> bool {
        !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Escape))
    }
}
