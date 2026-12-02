use eframe::egui;

#[derive(Default)]
pub struct ConnectingBanner {
    pub canceled: bool,
}

impl ConnectingBanner {
    pub fn show(ui: &mut egui::Ui, from_id: String) -> Self {
        let mut state = Self::default();

        ui.separator();
        ui.horizontal(|ui| {
            let hint_color = if ui.visuals().dark_mode {
                egui::Color32::YELLOW
            } else {
                egui::Color32::from_rgb(217, 119, 6)
            };
            ui.colored_label(hint_color, format!("點擊目標節點的 🔗 (起點: {from_id})"));
            if ui.small_button("取消").clicked() {
                state.canceled = true;
            }
        });

        state
    }
}
