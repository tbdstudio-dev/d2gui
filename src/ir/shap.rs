/// D2 內建 15 種標準形狀
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum D2Shape {
    // 基礎幾何
    Rectangle,
    Square,
    Circle,
    Oval,
    Diamond,
    Hexagon,
    Parallelogram,
    // 系統架構
    Cylinder,
    StoredData,
    Queue,
    Cloud,
    Package,
    Page,
    Person,
    Callout,
    Image,
}

impl D2Shape {
    pub const ALL: &'static [D2Shape] = &[
        D2Shape::Rectangle,
        D2Shape::Square,
        D2Shape::Circle,
        D2Shape::Oval,
        D2Shape::Diamond,
        D2Shape::Hexagon,
        D2Shape::Parallelogram,
        D2Shape::Cylinder,
        D2Shape::StoredData,
        D2Shape::Queue,
        D2Shape::Cloud,
        D2Shape::Package,
        D2Shape::Page,
        D2Shape::Person,
        D2Shape::Callout,
        D2Shape::Image,
    ];

    /// D2 語法規則：該形狀是否允許作為容器
    pub fn can_be_container(&self) -> bool {
        !matches!(self, D2Shape::Image)
    }

    /// 根據當前物件的角色（是否為容器、未來也可加更多條件）回傳允許選擇的形狀清單
    pub fn available_shapes(is_container: bool) -> impl Iterator<Item = D2Shape> {
        Self::ALL
            .iter()
            .copied()
            .filter(move |s| !is_container || s.can_be_container())
    }

    pub fn as_d2(&self) -> &'static str {
        match self {
            D2Shape::Rectangle => "rectangle",
            D2Shape::Square => "square",
            D2Shape::Circle => "circle",
            D2Shape::Oval => "oval",
            D2Shape::Diamond => "diamond",
            D2Shape::Hexagon => "hexagon",
            D2Shape::Parallelogram => "parallelogram",
            D2Shape::Cylinder => "cylinder",
            D2Shape::StoredData => "stored_data",
            D2Shape::Queue => "queue",
            D2Shape::Cloud => "cloud",
            D2Shape::Package => "package",
            D2Shape::Page => "page",
            D2Shape::Person => "person",
            D2Shape::Callout => "callout",
            D2Shape::Image => "image",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            D2Shape::Rectangle => "方塊 (rectangle)",
            D2Shape::Square => "正方形 (square)",
            D2Shape::Circle => "圓形 (circle)",
            D2Shape::Oval => "橢圓 (oval)",
            D2Shape::Diamond => "菱形 (diamond)",
            D2Shape::Hexagon => "六角形 (hexagon)",
            D2Shape::Parallelogram => "平行四邊形 (parallelogram)",
            D2Shape::Cylinder => "資料庫 (cylinder)",
            D2Shape::StoredData => "儲存槽 (stored_data)",
            D2Shape::Queue => "佇列 (queue)",
            D2Shape::Cloud => "雲端 (cloud)",
            D2Shape::Package => "套件包 (package)",
            D2Shape::Page => "文件 (page)",
            D2Shape::Person => "使用者 (person)",
            D2Shape::Callout => "對話氣泡 (callout)",
            D2Shape::Image => "圖片 (image)",
        }
    }
}
