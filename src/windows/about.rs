use crate::ui::UiRootEntity;
use bevy::{
    input::mouse::{MouseScrollUnit, MouseWheel},
    prelude::*,
    text::FontSize,
    ui::RelativeCursorPosition,
    window::PrimaryWindow,
};
use vut::{HasModifier, SubWindow, VutEnvironment, Widget, WindowZOrderManager};

#[derive(Component)]
pub struct AboutWindow;

#[derive(Event)]
pub struct ToggleAboutWindow;

#[derive(Component)]
struct AboutBody;

pub struct AboutPlugin;

impl Plugin for AboutPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(toggle_about)
            .add_systems(Update, scroll_about);
    }
}

fn toggle_about(
    _: On<ToggleAboutWindow>,
    mut commands: Commands,
    root: Res<UiRootEntity>,
    about: Query<Entity, With<AboutWindow>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut order: ResMut<WindowZOrderManager>,
) {
    if let Ok(entity) = about.single() {
        commands.entity(entity).despawn();
        return;
    }
    let Ok(window) = windows.single() else {
        return;
    };
    let width = (window.width() - 32.).clamp(300., 660.);
    let height = (window.height() - 100.).clamp(220., 650.);
    commands.entity(root.0).with_children(|parent| {
        let entity = SubWindow::new("About", root.0)
            .frosted(true)
            .absolute()
            .left(Val::Px(((window.width() - width) * 0.5).max(0.)))
            .top(Val::Px(((window.height() - height) * 0.5).max(72.)))
            .width(Val::Px(width))
            .height(Val::Px(height))
            .min_size(Vec2::new(300., 220.))
            .flex_grow(0.)
            .spawn(parent, &VutEnvironment::default());
        let z = order.raise(entity).unwrap_or_else(|| order.next_z());
        parent
            .commands()
            .entity(entity)
            .insert((AboutWindow, z))
            .with_children(|win| {
                win.spawn((
                    AboutBody,
                    Node {
                        position_type: PositionType::Absolute,
                        top: Val::Px(40.),
                        bottom: Val::Px(12.),
                        left: Val::Px(12.),
                        right: Val::Px(12.),
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::axes(Val::Px(14.), Val::Px(12.)),
                        row_gap: Val::Px(8.),
                        overflow: Overflow::scroll_y(),
                        border_radius: BorderRadius::all(Val::Px(8.)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.08, 0.10, 0.14)),
                    ScrollPosition::default(),
                    RelativeCursorPosition::default(),
                ))
                .with_children(content);
            });
    });
}

const BLUE: Color = Color::srgb(0.48, 0.76, 1.);
const BODY: Color = Color::srgb(0.88, 0.91, 0.96);
const MUTED: Color = Color::srgb(0.67, 0.74, 0.82);

fn line(parent: &mut ChildSpawnerCommands, text: &str, size: f32, color: Color) {
    parent.spawn((
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        Node {
            flex_shrink: 0.,
            ..default()
        },
        Pickable::IGNORE,
    ));
}

fn heading(parent: &mut ChildSpawnerCommands, text: &str) {
    parent.spawn((
        Node {
            height: Val::Px(1.),
            margin: UiRect::vertical(Val::Px(4.)),
            flex_shrink: 0.,
            ..default()
        },
        BackgroundColor(Color::srgba(0.65, 0.8, 1., 0.2)),
        Pickable::IGNORE,
    ));
    line(parent, text, 16., BLUE);
}

fn content(body: &mut ChildSpawnerCommands) {
    line(body, "D2 GUI Editor", 25., Color::WHITE);
    line(
        body,
        concat!(
            "v",
            env!("CARGO_PKG_VERSION"),
            "   /   Prototype     ·     Rust + Bevy + Vut + WebAssembly + JavaScript"
        ),
        13.,
        MUTED,
    );
    line(
        body,
        "這是開發中的原型，歡迎到 GitHub 分享使用心得或回報問題。",
        14.,
        Color::srgb(1., 0.82, 0.38),
    );
    heading(body, "為什麼做這個編輯器？");
    line(
        body,
        "以前用 draw.io 畫架構圖，我常把時間花在對齊方塊、拉直連線。第一次試用 D2，寫下幾行文字就排好了整張圖。後來我發現，最常讓我停下來的，反而是想不起來樣式怎麼寫。",
        14.,
        BODY,
    );
    line(
        body,
        "所以我做了這個工具。你可以先在畫布上畫出關係，再對照 D2 Code 看語法，把最後的排版交給 D2。",
        14.,
        BODY,
    );
    heading(body, "畫布操作");
    line(
        body,
        "新增與編輯　按 + 新增圖形，點選圖形或連線可修改標籤、樣式或刪除。",
        14.,
        BODY,
    );
    line(
        body,
        "連線　按 ↗ 後依序點選圖形，按 Esc 或滑鼠右鍵完成。刪除圖形會移除包含它的整條連線。",
        14.,
        BODY,
    );
    line(
        body,
        "復原與重做　使用 Undo / Redo，或按 Ctrl + Z、Ctrl + Shift + Z。Mac 請用 Command 代替 Ctrl。",
        14.,
        BODY,
    );
    line(
        body,
        "預覽與下載　在 Toolbar 調整方向、主題或手繪風格，在 2D SVG 按 Download SVG 匯出。拖曳只改變畫布位置。",
        14.,
        BODY,
    );
    heading(body, "匯入與儲存");
    line(
        body,
        "按 In 貼上 D2 原始碼，匯入會取代畫布，目前只解析基本圖形與連線。直接修改 D2 Code 會更新 SVG，後續編輯畫布可能覆蓋手寫內容。",
        14.,
        BODY,
    );
    line(
        body,
        "網頁版會在這個瀏覽器自動儲存 D2 原始碼和圖形位置。清除網站資料會移除紀錄，重要內容請另存備份。",
        14.,
        BODY,
    );
    line(
        body,
        "D2 在瀏覽器內編譯。若使用外部圖示，瀏覽器可能會向圖示來源或代理伺服器發出請求。",
        13.,
        MUTED,
    );
    heading(body, "開發進度");
    line(
        body,
        "已支援畫布編輯、復原與重做、基礎匯入及 SVG 匯出。進階 D2 語法與畫布雙向同步尚未支援。",
        14.,
        BODY,
    );
    link(body, "繪圖引擎　D2 Language", "https://d2lang.com");
    link(
        body,
        "工作室名稱還在想　/　GitHub",
        "https://github.com/tbdstudio-dev/d2gui",
    );
    line(body, "© 2026 All Rights Reserved.", 12., MUTED);
}

fn link(parent: &mut ChildSpawnerCommands, label: &str, url: &'static str) {
    #[cfg(target_arch = "wasm32")]
    parent
        .spawn((Node {
            align_self: AlignSelf::Start,
            flex_shrink: 0.,
            padding: UiRect::vertical(Val::Px(3.)),
            ..default()
        },))
        .with_children(|row| line(row, &format!("{label} ↗"), 14., BLUE))
        .observe(move |mut click: On<PointerClick>| {
            click.propagate(false);
            if click.button == PointerButton::Primary
                && let Some(window) = web_sys::window()
            {
                let _ = window.open_with_url_and_target_and_features(
                    url,
                    "_blank",
                    "noopener,noreferrer",
                );
            }
        });
    #[cfg(not(target_arch = "wasm32"))]
    line(parent, &format!("{label}  {url}"), 14., BLUE);
}

fn scroll_about(
    mut wheel: MessageReader<MouseWheel>,
    mut body: Query<(&RelativeCursorPosition, &ComputedNode, &mut ScrollPosition), With<AboutBody>>,
) {
    let Ok((cursor, node, mut scroll)) = body.single_mut() else {
        return;
    };
    if !cursor.cursor_over() {
        return;
    }
    let max = ((node.content_size().y - node.size().y) * node.inverse_scale_factor()).max(0.);
    for event in wheel.read() {
        let scale = match event.unit {
            MouseScrollUnit::Line => 32.,
            MouseScrollUnit::Pixel => 1.,
        };
        scroll.y = (scroll.y - event.y * scale).clamp(0., max);
    }
}
