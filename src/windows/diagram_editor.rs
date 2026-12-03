use super::{EditorState, EditorWindow};
use eframe::egui;

pub struct DiagramEditorWindow {
    selected_node_id: Option<String>,
    selected_edge_id: Option<String>,
    connecting_from: Option<String>,
    zoom: f32,
    pan_offset: egui::Vec2,
}

impl Default for DiagramEditorWindow {
    fn default() -> Self {
        Self {
            selected_node_id: None,
            selected_edge_id: None,
            connecting_from: None,
            zoom: 1.0,
            pan_offset: egui::Vec2::ZERO,
        }
    }
}

impl EditorWindow for DiagramEditorWindow {
    fn title(&self) -> &'static str {
        "🎨 圖形編輯器"
    }

    fn ui(&mut self, ui: &mut egui::Ui, state: &mut EditorState) {
        let mut need_sync = false;

        crate::components::bottom_bar::render_bottom_bar(ui, &mut self.zoom, &state.ir.config.vars);
        need_sync |= crate::components::top_toolbox::render_top_toolbar(ui, &mut state.ir);
        // 2. 第二排動態屬性列（支援頂層與容器內節點）
        if let Some(sel_id) = self.selected_node_id.clone() {
            let result = crate::components::node_toolbox::NodeToolbox::render_node_toolbox(
                ui,
                &mut state.ir,
                sel_id,
            );
            need_sync |= result.need_sync;
            if result.deleted {
                self.selected_node_id = None;
            }
        } else if let Some(edge_id) = self.selected_edge_id.clone() {
            let result = crate::components::edge_toolbox::EdgeToolbox::render_edge_toolbox(
                ui,
                &mut state.ir,
                edge_id,
            );
            need_sync |= result.need_sync;
            if result.deleted {
                self.selected_edge_id = None;
            }
        } else if let Some(from_id) = self.connecting_from.clone() {
            let res = crate::components::connecting_banner::ConnectingBanner::show(ui, from_id);
            if res.canceled {
                self.connecting_from = None;
            }
        }

        ui.separator();

        // 3. 下方繪圖畫布（支援容器大框框、跨容器連線、滾輪縮放與右下角懸浮縮放條）
        let canvas_res = crate::components::diagram_canvas::DiagramCanvas::show(
            ui,
            crate::components::diagram_canvas::CanvasContext {
                state,
                zoom: &mut self.zoom,
                pan_offset: &mut self.pan_offset, // 👈 3. 把可變借用傳進去
                selected_node_id: &mut self.selected_node_id,
                selected_edge_id: &mut self.selected_edge_id,
                connecting_from: &mut self.connecting_from,
            },
        );
        need_sync |= canvas_res.need_sync;

        crate::components::render_add_var_popup(ui, &mut state.ir.config.vars, &mut need_sync);
        crate::components::add_obj_modal::render_add_obj_popup(ui, &mut state.ir, &mut need_sync);
        crate::components::import_modal::render_import_modal(ui, &mut state.ir, &mut need_sync);
        crate::components::rename_node_modal::render_rename_node_popup(
            ui,
            &mut state.ir,
            &mut self.selected_node_id,
            &mut need_sync,
        );

        // keyboard 按 Esc 會關閉各種模式
        if crate::events::keyboard::KeyboardHandler::is_escape_pressed(ui) {
            self.selected_node_id = None;
            self.selected_edge_id = None;
            self.connecting_from = None;
        }

        if need_sync {
            state.sync_d2_code();
        }
    }
}
