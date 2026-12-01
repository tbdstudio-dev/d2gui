use d2gui::D2WrapApp;

//pub use app::D2WrapApp;

// 1. 桌面版進入點 (cargo run)
#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    tracing_subscriber::fmt::init(); // 輸出到終端機

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1024.0, 768.0]),
        ..Default::default()
    };

    eframe::run_native(
        "D2 GUI Editor",
        options,
        Box::new(|cc| Ok(Box::new(D2WrapApp::new(cc)))),
    )
}

// 2. 網頁 WASM 版進入點 (trunk serve)
#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;

    tracing_wasm::set_as_global_default(); // 轉發到瀏覽器 F12 Console

    let web_options = eframe::WebOptions::default();

    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .expect("No window")
            .document()
            .expect("No document");

        let canvas = document
            .get_element_by_id("the_canvas_id")
            .expect("Failed to find the_canvas_id")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("the_canvas_id was not a HtmlCanvasElement");

        let start_result = eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| Ok(Box::new(D2WrapApp::new(cc)))),
            )
            .await;

        if let Err(e) = start_result {
            tracing::error!("Failed to start eframe: {e:?}");
        }
    });
}
