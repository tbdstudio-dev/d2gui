#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = parseD2ToStructuredJson)]
    pub async fn parse_d2_to_structured_json(d2_source: &str) -> wasm_bindgen::JsValue;
}

// 讓本機桌面編譯或 rust-analyzer 檢查時也能正常通過的佔位版本
#[cfg(not(target_arch = "wasm32"))]
pub async fn parse_d2_to_structured_json(_d2_source: &str) -> String {
    r#"{"ok":false,"error":"僅支援在瀏覽器 WASM 環境執行"}"#.to_string()
}

#[cfg(target_arch = "wasm32")]
pub async fn call_parse_d2(d2_source: &str) -> Option<String> {
    parse_d2_to_structured_json(d2_source).await.as_string()
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn call_parse_d2(_d2_source: &str) -> Option<String> {
    Some(r#"{"ok":false,"error":"僅支援在瀏覽器 WASM 環境執行"}"#.to_string())
}
