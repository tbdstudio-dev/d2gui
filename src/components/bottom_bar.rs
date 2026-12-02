use eframe::egui;
pub fn render_bottom_bar(ui: &mut egui::Ui, zoom: &mut f32, vars: &crate::ir::D2Vars) {
    if *zoom <= 0.0 {
        *zoom = 1.0;
    }

    egui::Panel::bottom("diagram_bottom_bar")
        .default_size(32.0)
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                if ui.button("➕ var").clicked() {
                    crate::components::open_add_var_popup(ui, vars);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button(format!("{:.0}%", *zoom * 100.0))
                        .on_hover_text("點擊重置為 100%")
                        .clicked()
                    {
                        *zoom = 1.0;
                    }
                    if ui.small_button("＋").on_hover_text("放大").clicked() {
                        *zoom = (*zoom + 0.1).clamp(0.4, 2.0);
                    }
                    ui.add(
                        egui::Slider::new(zoom, 0.4..=2.0)
                            .show_value(false)
                            .trailing_fill(true),
                    );
                    if ui.small_button("－").on_hover_text("縮小").clicked() {
                        *zoom = (*zoom - 0.1).clamp(0.4, 2.0);
                    }
                });
            });
        });
}
