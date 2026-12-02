# D2 Visual Studio (Prototype)

透過 **Rust + WebAssembly + JavaScript** 打造的視覺化 [D2](https://d2lang.com) 架構圖編輯器，讓使用者透過畫布拖曳與變數快速生成架構圖。

🌐 **線上體驗（Live Demo）**：👉 **[https://d2gui.tbdstudio.dev/](https://d2gui.tbdstudio.dev/)**

> 🤖 **AI 協作開發專案**：本專案從架構設計、Rust/WASM 跨語言橋接到介面互動細節，皆由作者與 **Google Gemini** 協作開發完成。

## 💡 為什麼開發這個工具？（從 draw.io ➔ Mermaid ➔ D2）

過去在畫系統架構圖時，經歷過三個階段的工具演進：

1. **傳統拖拉工具（draw.io）**：使用 [draw.io](https://drawio.com) 時，常為了線條拉得不夠直、方塊邊界沒對齊或新增節點就要整張重排而花大量時間微調。
2. **文字轉圖表初體驗（Mermaid）**：接觸到「Diagram-as-Code（文字即圖表）」後，體會到用純文字寫架構圖並放進 Git 版控的便利；但當架構變複雜、需要多層容器巢狀包覆或客製化樣式時，排版彈性與語法限制仍顯得綁手綁腳。
3. **遇見 D2，誕生 `d2gui`**：現代化的 [D2](https://d2lang.com) 自動排版引擎一瞬間就能產出乾淨俐落的圖表，但日常撰寫時許多高頻率重複的基礎樣式語法（形狀、顏色、箭頭、變數）很容易忘記。因此打造了這個輕量 GUI 輔助工具——雖不追求涵蓋 D2 所有進階語法，但足以應付日常 80% 的基礎架構圖需求，希望能降低門檻讓更多人輕鬆入門 D2！

## ✨ 核心功能

- **視覺化畫布編輯**：支援容器群組、多層巢狀自動縮放、節點連線與動態屬性調整。
- **變數系統**：透過 `${變數名}` 即時建立變數引用與畫布虛線依賴追蹤。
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
