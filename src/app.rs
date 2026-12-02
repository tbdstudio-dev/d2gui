use crate::ir::D2Ir;
use crate::windows::{
    EditorState, EditorWindow, code_view::CodeWindow, diagram_editor::DiagramEditorWindow,
    preview::PreviewWindow,
};
use eframe::egui;
use egui_dock::{DockArea, DockState, NodeIndex, Style, TabViewer};
use std::sync::{Arc, Mutex};

const AUTOSAVE_KEY: &str = "d2_autosave_code";

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Editor,
    About,
}

/// 實作 egui_dock 的 TabViewer，橋接我們自己的 EditorWindow Trait
struct D2TabViewer<'a> {
    state: &'a mut EditorState,
}

impl TabViewer for D2TabViewer<'_> {
    type Tab = Box<dyn EditorWindow>;

    fn id(&mut self, tab: &mut Self::Tab) -> egui::Id {
        egui::Id::NULL.with(tab.title())
    }

    fn title(&mut self, tab: &mut Self::Tab) -> egui::WidgetText {
        tab.title().into()
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Self::Tab) {
        tab.ui(ui, self.state);
    }

    fn closeable(&mut self, _tab: &mut Self::Tab) -> bool {
        true
    }
}

pub struct D2WrapApp {
    selected_tab: Tab,
    state: EditorState,
    dock_state: DockState<Box<dyn EditorWindow>>,
    restore_slot: Arc<Mutex<Option<D2Ir>>>, // 👈 用於接住啟動時從 localStorage 還原的 D2Ir
}

impl Default for D2WrapApp {
    fn default() -> Self {
        let mut dock_state = DockState::new(vec![
            Box::new(DiagramEditorWindow::default()) as Box<dyn EditorWindow>
        ]);

        let [_, right] = dock_state.main_surface_mut().split_right(
            NodeIndex::root(),
            0.65,
            vec![Box::new(CodeWindow)],
        );

        dock_state.main_surface_mut().split_below(
            right,
            0.5,
            vec![Box::new(PreviewWindow::default())],
        );

        Self {
            selected_tab: Tab::Editor,
            state: EditorState::default(),
            dock_state,
            restore_slot: Arc::new(Mutex::new(None)),
        }
    }
}

impl D2WrapApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self::default();
        tracing::info!("start app!");
        if let Some(storage) = cc.storage {
            tracing::info!("get storage");
            if let Some(saved_code) = storage.get_string(AUTOSAVE_KEY) {
                tracing::info!("start to load saved data.");
                if !saved_code.trim().is_empty() {
                    app.state.ir = D2Ir::default();
                    app.state.d2_code = saved_code.clone();

                    let slot = app.restore_slot.clone();
                    let ctx = cc.egui_ctx.clone(); // 👈 拿一份 egui Context

                    wasm_bindgen_futures::spawn_local(async move {
                        if let Some(json_str) = crate::bridge::call_parse_d2(&saved_code).await {
                            if let Ok(restored_ir) =
                                D2Ir::from_compiled_json(&json_str, &saved_code)
                            {
                                *slot.lock().unwrap() = Some(restored_ir);
                                ctx.request_repaint();
                                tracing::info!("finsh load");
                            }
                        }
                    });
                }
            }
        }

        app
    }

    fn toggle_dock_tab(
        &mut self,
        ui: &mut egui::Ui,
        title: &'static str,
        factory: fn() -> Box<dyn EditorWindow>,
    ) {
        let found = self.dock_state.find_tab_from(|t| t.title() == title);
        let mut is_open = found.is_some();

        if ui.toggle_value(&mut is_open, title).clicked() {
            if let Some(location) = found {
                self.dock_state.remove_tab(location);
            } else {
                self.dock_state.push_to_first_leaf(factory());
            }
        }
    }

    fn render_editor_tab(&mut self, ui: &mut egui::Ui) {
        egui::Panel::right("editor_right_links")
            .default_size(180.0)
            .resizable(false)
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.vertical_centered(|ui| {
                    ui.heading("視窗列表");
                });
                ui.separator();

                ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                    self.toggle_dock_tab(ui, "🎨 圖形編輯器", || {
                        Box::new(DiagramEditorWindow::default())
                    });
                    self.toggle_dock_tab(ui, "📄 D2 原始碼", || Box::new(CodeWindow));
                    self.toggle_dock_tab(ui, "🖼 D2 結果", || {
                        Box::new(PreviewWindow::default())
                    });
                });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            DockArea::new(&mut self.dock_state)
                .style(Style::from_egui(ui.style().as_ref()))
                .show_inside(
                    ui,
                    &mut D2TabViewer {
                        state: &mut self.state,
                    },
                );
        });
    }
}

impl eframe::App for D2WrapApp {
    // 2. eframe 內建定時 & 關閉分頁時自動將 d2_code 寫入瀏覽器 localStorage
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string(AUTOSAVE_KEY, self.state.d2_code.clone());
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // 3. 檢查啟動時的 localStorage 存檔是否已還原完畢
        if let Some(restored_ir) = self.restore_slot.lock().unwrap().take() {
            self.state.ir = restored_ir;
            self.state.sync_d2_code();
        }

        #[cfg(target_arch = "wasm32")]
        crate::windows::preview::hide_svg_overlay();

        egui::Panel::top("top_bar").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                egui::widgets::global_theme_preference_buttons(ui);
                ui.separator();

                ui.selectable_value(&mut self.selected_tab, Tab::Editor, "🎨 畫布編輯");
                ui.selectable_value(&mut self.selected_tab, Tab::About, "About");

                ui.separator();
                // 4. 順手加上一顆「清空畫布」按鈕，方便使用者隨時開啟新白紙
                if ui.button("🗑 清空畫布").clicked() {
                    self.state.ir = D2Ir::default();
                    self.state.sync_d2_code();
                }
            });
        });

        egui::CentralPanel::default().show(ui, |ui| match self.selected_tab {
            Tab::Editor => self.render_editor_tab(ui),
            Tab::About => {
                ui.scope(|ui| {
                    // 局部放大這個區塊內的所有字體尺寸（不影響外部編輯器 UI）
                    for (text_style, font_id) in ui.style_mut().text_styles.iter_mut() {
                        font_id.size *= 1.7;
                        let _ = text_style;
                    }

                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.heading("D2 Visual Studio (Prototype)");
                        ui.weak("Rust + 一點 JavaScript + WebAssembly 驅動的 D2 視覺化架構圖編輯器");
                        ui.add_space(4.0);
                        ui.colored_label(
                            egui::Color32::from_rgb(250, 204, 21),
                            "⚠ 本工具目前為早期原型（Prototype）版本，歡迎體驗與回饋建議！",
                        );
                        ui.add_space(14.0);

                        // 1. 開發初衷（放在最前面，建立情感與痛點共鳴）
                        ui.strong("💡 為什麼開發這個工具？");
                        ui.add_space(4.0);
                        ui.label("過去使用 draw.io 這類傳統工具畫架構圖時，常常為了線條拉得不夠直、方塊與文字位置對不齊而調來調去；接觸 D2 後發現它非常驚豔——自動排版引擎雖然未必 100% 完美，但往往一瞬間就能產出比手動微調半天還要乾淨俐落的圖表。");
                        ui.add_space(6.0);
                        ui.label("不過在日常撰寫 D2 時，許多高頻率重複的基本樣式語法卻很容易忘記。因此我想打造一個輕量的 GUI 視覺化輔助工具：雖然無法涵蓋 D2 的所有進階語法，但足以應付日常 80% 的基礎架構圖需求，也希望能藉此降低門檻，幫助更多人輕鬆入門 D2 這樣優秀的「文字轉架構圖（Diagram-as-Code）」工具！");
                        ui.add_space(14.0);

                        // 2. 核心特色
                        ui.strong("✨ 核心特色");
                        ui.add_space(4.0);
                        ui.label("• 視覺化生成：透過畫布拖曳與變數卡牌，即時編譯標準 D2 語法與 SVG 向量圖。");
                        ui.label("• 100% 本機運算：D2 引擎運行於瀏覽器 WASM，所有架構圖均不上傳伺服器，隱私零風險。");
                        ui.label("• 本機自動存檔：編輯進度約每 30 秒自動暫存於瀏覽器 localStorage，重新整理不遺失。");
                        ui.add_space(14.0);

                        // 3. 操作小抄
                        ui.strong("⌨ 操作小抄");
                        ui.add_space(4.0);
                        ui.label("• 引用變數：在方塊或連線文字輸入 ${變數名}，底部卡牌會自動關聯追蹤虛細線。");
                        ui.label("• 匯入修改：支援貼上現有 .d2 原始碼一鍵轉換回視覺方塊編輯（目前僅支援基礎核心語法解析）。");
                        ui.add_space(14.0);

                        // 4. 開發路線圖
                        ui.strong("🚧 開發路線圖（Roadmap）");
                        ui.add_space(4.0);
                        ui.label("• [已完成] 基本容器、連線、變數卡牌、.d2 匯入與本機自動存檔");
                        ui.label("• [規劃中] 畫布交互升級：支援滑鼠右鍵選單與鍵盤快捷鍵操作");
                        ui.label("• [規劃中] 更多 D2 語法：圖表標題（Title）、多步驟動畫分頁（Steps）等");
                        ui.add_space(14.0);
                        ui.separator();
                        ui.add_space(8.0);

                        // 5. 引擎致謝與工作室署名
                        ui.horizontal(|ui| {
                            ui.weak("核心繪圖引擎：");
                            ui.hyperlink_to("D2 Language", "https://d2lang.com");
                        });

                        ui.add_space(4.0);

                        ui.horizontal(|ui| {
                            ui.weak("Powered by");
                            ui.hyperlink_to("工作室名稱還在想", "https://github.com/tbdstudio-dev/d2gui");
                            ui.weak("• © 2026 All Rights Reserved.");
                        });
                    });
                });
            }
        });

        let modal_flag_id = egui::Id::unique("add_obj_popup_state");
        if ui
            .data(|d| {
                d.get_temp::<crate::components::add_obj_modal::AddObjPopupState>(modal_flag_id)
            })
            .unwrap_or_default()
            .get_open_state()
        {
            #[cfg(target_arch = "wasm32")]
            crate::windows::preview::hide_svg_overlay();
        }
    }
}
