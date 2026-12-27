# D2 GUI Editor（VUT 版）

在瀏覽器裡畫出系統架構，讓 [D2](https://d2lang.com/) 負責排版。你可以一邊在畫布上連接圖形，一邊對照產生的 D2 原始碼與 SVG 預覽。這個編輯器目前仍是開發中的原型。

[線上體驗](https://d2gui.tbdstudio.dev/) · [回報問題與建議](https://github.com/tbdstudio-dev/d2gui/issues) · [舊版 egui](https://github.com/tbdstudio-dev/d2gui/tree/egui-deprecated)

## 為什麼做這個編輯器？

以前用 draw.io 畫架構圖，我常把時間花在對齊方塊、拉直連線。後來接觸 Mermaid，發現用文字描述架構還有一個好處，圖表可以跟程式碼一起放進 Git，修改時也看得出差異。

換到 D2 之後，排版省事了，但每次想改個箭頭、調整字色，還是常常得停下來查語法。於是我做了這個工具。你可以先用滑鼠畫出關係，再從旁邊的原始碼看到剛才的操作怎麼用 D2 表達。

## 試畫第一張圖

> [!CAUTION]
> **D2 原始碼匯入仍在開發中，目前僅供試用。**
>
> 即使原始碼能在 D2 正常編譯，匯入後的畫布仍可能缺少圖形、連線或樣式。**匯入會取代目前畫布，請先備份手上的圖，並保留要匯入的原始檔。**

建議先用下面的範例試試看。在工具列的 **File** 群組點選 **Import D2 Source Code**，貼上範例並匯入。

```d2
direction: right
client: "瀏覽器"
backend: "後端服務" {
  api: "API" {
    style.font-size: 22
    style.font-color: "#2457C5"
  }
  db: "資料庫" {
    shape: cylinder
  }
}
client -> backend.api
backend.api -> backend.db
```

1. 點選畫布上的 **API**，調整 **Font size**，或在 **Font color** 輸入 `#A31ED2`。按 **Save** 後，在 **D2 Source Code** 看看哪些屬性改變了。
2. 拖曳「後端服務」，觀察子圖形如何一起移動。畫布位置只用來整理工作區，**2D SVG** 由 D2 自動排版。想改變輸出方向，可以在 **Layout** 調整 **Direction**。
3. 在 **2D SVG** 視窗點選右上角的 **Export**，可匯出原始 **SVG**，或轉存為 **PNG / JPG / WebP** 與動態 **GIF**（支援流動箭頭與多頁動畫）。

## 工具列與編輯操作

| 群組 | 功能 |
| --- | --- |
| File | **匯入（僅供試用）**　貼上 D2 原始碼，嘗試轉成可編輯的圖形與連線。 |
| Mode | 切換連線或連續刪除模式。游標旁的藍色連線、紅色垃圾桶會提示目前模式。 |
| Edit | 新增圖形、文字、UML 類別或 SQL 資料表，復原與重做畫布操作。 |
| Layout | 設定排版方式、方向與排版引擎。可選 Grid、Sequence、Cycle 等排版方式。 |
| Style | 切換手繪風格與圖表主題。 |

- **連線**　依序點選圖形，按 `Esc` 或滑鼠右鍵完成。Grid 模式下，不能直接連接容器與其內部圖形，紅框會提示受限制的目標。
- **刪除**　點選垃圾桶後可連續刪除圖形或連線。刪除圖形也會移除相關連線。按 `Esc`、滑鼠右鍵或再點垃圾桶退出。
- **重疊連線**　點選重疊處，將滑鼠移到選單項目上預覽對應路徑，再選擇要編輯或刪除的連線。
- **圖形屬性**　使用 **Parent Container** 建立巢狀容器。**D2 Width** 和 **D2 Height** 只影響 D2 輸出，留白交由 D2 決定。圓形與正方形只需填一邊。
- **字級與顏色**　字級可設為 8–100。點色塊上的「＋」開啟瀏覽器選色器，或選用色票、輸入 HEX 色碼。按 **Auto** 恢復主題配色。
- **多頁圖表（Board Types）**　支援 **Steps**、**Scenarios** 與 **Layers** 三種模式，可新增、重新命名、複製、排序分頁，並在 **2D SVG** 視窗即時輪播預覽與匯出動態 GIF。`Steps` 會累積繼承前頁、`Scenarios` 只繼承 Base、`Layers` 各頁獨立；繼承而來的節點與連線會反灰鎖定（不可誤改／誤刪，但可作為連線端點），非父層分頁則自動隱藏。
- **變數卡片（Variables）**　在畫布底部管理 D2 `vars` 變數卡片，點選可編輯或檢視引用關係。
- **快捷鍵**　在沒有開啟彈窗且未聚焦輸入框時，支援單鍵切換工具列：
  - `I` 匯入 D2、`A` 新增圖形、`C` 連線模式、`D` / `Delete` / `Backspace` 刪除模式、`Esc` 退出模式
  - `L` 切換 Layout、`R` 切換 Direction、`E` 切換 Engine、`S` 切換手繪風格、`T` / `Shift+T` 切換主題
  - `Ctrl+Z` 復原、`Ctrl+Shift+Z` 或 `Ctrl+Y` 重做（macOS 請將 `Ctrl` 換成 `Command`）
  - 彈出視窗內支援 `Esc` 取消、`Enter` 套用（多行輸入框內為 `Ctrl/Cmd+Enter`）

## 原始碼、預覽與儲存

**直接修改 D2 Source Code 會更新 SVG 預覽，但不會重建畫布。** 接著操作畫布可能覆蓋手寫內容。若要試用匯入功能，請先另存一份原始碼，再透過 **File** 匯入。匯入後請對照原圖檢查結果，避免用產生的程式碼覆蓋原始檔。

瀏覽器會把 D2 原始碼與畫布位置存入 `localStorage`。清除網站資料會移除紀錄，重要圖表建議另存為 `.d2` 檔。D2 在瀏覽器內編譯，圖表引用外部圖示時，瀏覽器可能向圖示來源或代理伺服器發出請求。

## 本機執行

請準備 [rustup](https://rustup.rs/)、Bash、curl、tar，以及支援 WebGPU 的瀏覽器。在專案根目錄執行以下指令。[rust-toolchain.toml](rust-toolchain.toml) 會指定 Rust nightly。

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
bash download-d2.sh
trunk serve
```

首次執行要用 [download-d2.sh](download-d2.sh) 下載專案指定的 D2 Nightly。腳本會替換 `assets/d2/` 內的檔案，並同步 D2 隨附的授權聲明。之後開發時直接執行 `trunk serve`，開啟終端機顯示的本機網址即可。

### 測試與部署

```bash
cargo test --locked
trunk build --release
```

將 `dist/` 的內容部署到網站根目錄，並透過 HTTPS 提供服務。網頁會從 `/assets/d2/browser/index.js` 載入引擎。若要使用 D2 圖示庫，請參照 [Trunk.toml](Trunk.toml)，在正式環境將 `/d2-icons/` 代理至 `https://icons.d2lang.com/`。

## 技術與版本

- **應用程式與介面**　Rust、Bevy、VUT、Parley，透過 WebAssembly 在瀏覽器執行。
- **圖表編譯**　透過 JavaScript 呼叫 [D2](https://github.com/d2lang/d2) 的 `@d2lang/d2` WebAssembly 套件。
- **分支**　`main` 是目前開發的 VUT 版。`egui-deprecated` 保留舊版原始碼與歷史，已停止維護。

第三方元件、字型與圖示的授權可在 **About → 第三方授權** 或 [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) 查閱。更新相依套件後，執行 `python3 scripts/licenses.py` 重新產生清單，使用 `python3 scripts/licenses.py --check` 檢查是否已同步。

---

Powered by [工作室名稱還在想](https://github.com/tbdstudio-dev) • © 2026 All Rights Reserved
