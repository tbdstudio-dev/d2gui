# D2 Visual Studio (Prototype)

透過 **Rust + WebAssembly + JavaScript** 打造的視覺化 [D2](https://d2lang.com) 架構圖編輯器，讓使用者透過畫布拖曳與變數卡牌快速生成架構圖。

> 🤖 **AI 協作開發專案**：本專案從架構設計、Rust/WASM 跨語言橋接到介面互動細節，皆由作者與 **Google Gemini** 協作開發完成。

## ✨ 核心功能

- **視覺化畫布編輯**：支援容器群組、多層巢狀自動縮放、節點連線與動態屬性調整。
- **變數卡牌系統**：透過 `${變數名}` 即時建立變數引用與畫布虛線依賴追蹤。
- **100% 本機運算**：內建 `@terrastruct/d2` WASM 引擎，所有圖表均在瀏覽器端即時編譯為 SVG，不上傳任何伺服器。
- **雙向匯入與自動存檔**：支援貼上現有 `.d2` 原始碼還原為視覺方塊，並自動暫存進度於 `localStorage`。

## 🚀 本機執行

```bash
# 安裝 WASM 編譯目標與 Trunk
rustup target add wasm32-unknown-unknown
cargo install trunk

# 啟動本機開發伺服器
trunk serve
```

## 🛠 技術棧

- **Frontend / UI**: Rust, `eframe` (`egui` + `egui_dock`), WebAssembly
- **Diagram Engine**: `@terrastruct/d2` (JavaScript / WASM)
- **Deployment**: Cloudflare Pages

---

Powered by **工作室名稱還在想 (TBD Studio)** • © 2026

