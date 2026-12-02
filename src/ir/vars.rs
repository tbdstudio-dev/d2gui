use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct CustomVar {
    pub value: String,
    pub enabled: bool,
    pub show_links: bool,
}

impl Default for CustomVar {
    fn default() -> Self {
        Self {
            value: String::new(),
            enabled: true,
            show_links: true,
        }
    }
}

pub const D2_THEMES: &[(i32, &str)] = &[
    // 亮色系主題 (Light Themes)
    (0, "0 - Neutral Default (中性預設)"),
    (1, "1 - Neutral Grey (中性灰)"),
    (3, "3 - Flagship Terrastruct (旗艦藍)"),
    (4, "4 - Cool Classics (冷色經典)"),
    (5, "5 - Mixed Berry Blue (莓果藍)"),
    (6, "6 - Grape Soda (葡萄蘇打)"),
    (7, "7 - Aubergine (茄紫)"),
    (8, "8 - Colorblind Clear (色盲友善)"),
    (100, "100 - Vanilla Nitro Cola (香草可樂)"),
    (101, "101 - Orange Creamsicle (橘子雪糕)"),
    (102, "102 - Shirley Temple (紅石榴)"),
    (103, "103 - Earth Tones (大地色系)"),
    (104, "104 - Everglade Green (沼澤綠)"),
    (105, "105 - Buttered Toast (奶油吐司)"),
    (300, "300 - Origami (摺紙工藝)"),
    (301, "301 - C4 (C4 架構風)"),
    (302, "302 - Terminal (亮色終端機)"),
    (303, "303 - Earth Tones Alt (大地色系 II)"),
    // 暗色系主題 (Dark Themes)
    (200, "200 - Dark Mauve (暗紫夜色)"),
    (201, "201 - Dark Flagship Terrastruct (暗黑旗艦)"),
];

/// 官方排版引擎選單
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutEngine {
    Dagre, // 預設階層排版
    Elk,   // 適合複雜容器嵌套與大型架構
    Tala,  // Terrastruct 官方自研架構圖引擎
}

impl LayoutEngine {
    pub const ALL: &'static [LayoutEngine] =
        &[LayoutEngine::Dagre, LayoutEngine::Elk, LayoutEngine::Tala];

    pub fn parse(s: &str) -> Self {
        match s {
            "dagre" => LayoutEngine::Dagre,
            "elk" => LayoutEngine::Elk,
            "tala" => LayoutEngine::Tala,
            _ => panic!("wrong engine string: {}", s),
        }
    }
    pub fn as_d2(&self) -> &'static str {
        match self {
            LayoutEngine::Dagre => "dagre",
            LayoutEngine::Elk => "elk",
            LayoutEngine::Tala => "tala",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            LayoutEngine::Dagre => "引擎: Dagre (預設)",
            LayoutEngine::Elk => "引擎: ELK (複雜群組)",
            LayoutEngine::Tala => "引擎: TALA (進階)",
        }
    }
}

/// 對應 D2 的 vars.d2-config 官方引擎設定
#[derive(Clone, Debug, Default, PartialEq)]
pub struct D2Config {
    pub sketch: bool,
    pub theme_id: Option<i32>, // 例如 0 (預設), 200 (暗黑終端機), 300 (旗艦藍)
    pub layout_engine: Option<LayoutEngine>,
    pub animate_interval: Option<u32>, // 毫秒，例如 Some(1200)
}

/// 對應頂層的 vars: { ... } 區塊
#[derive(Clone, Debug, Default, PartialEq)]
pub struct D2Vars {
    pub d2_config: D2Config,
    /// 使用者自訂變數（用 BTreeMap 確保輸出順序固定，不會每次重排閃爍）
    pub custom_vars: BTreeMap<String, CustomVar>,
}

impl D2Vars {
    /// 判斷是否為空（若全為預設值，Codegen 就不會輸出多餘的 vars 區塊）
    pub fn is_empty(&self) -> bool {
        !self.d2_config.sketch
            && self.d2_config.theme_id.is_none()
            && self.d2_config.layout_engine.is_none()
            && self.d2_config.animate_interval.is_none()
            && self.custom_vars.is_empty()
    }

    /// 產生保證不與現有變數重複的亂數名稱（供迷你小窗預設或按 🎲 時使用）
    pub fn next_random_name(&self, seed: u64) -> String {
        let mut attempt = 0u64;
        loop {
            let hash = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(attempt.wrapping_mul(1442695040888963407) ^ 0x9e3779b9);
            let suffix = (hash >> 32) & 0xfff;
            let name = format!("var_{suffix:03x}");
            if !self.custom_vars.contains_key(&name) {
                return name;
            }
            attempt += 1;
        }
    }

    pub fn to_d2_code(&self) -> Option<String> {
        if self.is_empty() {
            return None;
        }

        let mut lines = vec!["vars: {".to_string()];

        let mut config_lines = Vec::new();
        if self.d2_config.sketch {
            config_lines.push("    sketch: true".to_string());
        }
        if let Some(theme) = self.d2_config.theme_id {
            config_lines.push(format!("    theme-id: {theme}"));
        }
        if let Some(engine) = self.d2_config.layout_engine {
            config_lines.push(format!("    layout-engine: {}", engine.as_d2()));
        }
        if let Some(ms) = self.d2_config.animate_interval {
            config_lines.push(format!("    animate-interval: {ms}"));
        }

        if !config_lines.is_empty() {
            lines.push("  d2-config: {".to_string());
            lines.extend(config_lines);
            lines.push("  }".to_string());
        }

        for (k, var) in &self.custom_vars {
            if var.enabled {
                lines.push(format!("  {k}: \"{}\"", var.value));
            } else {
                lines.push(format!("  {k}: \"\""));
            }
        }

        lines.push("}".to_string());
        Some(lines.join("\n"))
    }
}
