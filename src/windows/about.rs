use crate::ui::UiRootEntity;
use bevy::{
    input::mouse::{MouseScrollUnit, MouseWheel},
    prelude::*,
    text::FontSize,
    ui::RelativeCursorPosition,
    window::PrimaryWindow,
};
use vut::{HasModifier, SubWindow, SvgIcon, VutEnvironment, Widget, WindowZOrderManager};

#[derive(Component)]
pub struct AboutWindow;

#[derive(Event)]
pub struct ToggleAboutWindow;

#[derive(Component)]
struct AboutBody;

#[derive(Component)]
struct AboutContent;

pub struct AboutPlugin;

impl Plugin for AboutPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(toggle_about)
            .add_systems(Update, (scroll_about, fit_footer));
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
                        overflow: Overflow {
                            x: OverflowAxis::Clip,
                            y: OverflowAxis::Scroll,
                        },
                        border_radius: BorderRadius::all(Val::Px(8.)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.08, 0.10, 0.14)),
                    ScrollPosition::default(),
                    RelativeCursorPosition::default(),
                ))
                .with_children(|viewport| {
                    viewport
                        .spawn((
                            AboutContent,
                            Node {
                                flex_direction: FlexDirection::Column,
                                flex_shrink: 0.,
                                padding: UiRect::axes(Val::Px(14.), Val::Px(12.)),
                                row_gap: Val::Px(8.),
                                ..default()
                            },
                        ))
                        .with_children(content);
                });
            });
    });
}

const BLUE: Color = Color::srgb(0.48, 0.76, 1.);
const BODY: Color = Color::srgb(0.88, 0.91, 0.96);
const MUTED: Color = Color::srgb(0.67, 0.74, 0.82);

fn line(parent: &mut ChildSpawnerCommands, text: &str, size: f32, color: Color) {
    parent.spawn((
        Text::new(text),
        TextLayout::linebreak(bevy::text::LineBreak::WordOrCharacter),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        Node {
            min_width: Val::ZERO,
            max_width: Val::Percent(100.),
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

fn tool(body: &mut ChildSpawnerCommands, svg: &'static str, description: &str) {
    body.spawn(Node {
        flex_direction: FlexDirection::Column,
        min_height: Val::Px(20.),
        padding: UiRect::left(Val::Px(30.)),
        flex_shrink: 0.,
        ..default()
    })
    .with_children(|row| {
        row.spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::ZERO,
            top: Val::ZERO,
            width: Val::Px(20.),
            height: Val::Px(20.),
            ..default()
        })
        .with_children(|icon| {
            SvgIcon::new(svg, 20.)
                .color(BLUE)
                .spawn(icon, &VutEnvironment::default());
        });
        line(row, description, 14., BODY);
    });
}

fn content(body: &mut ChildSpawnerCommands) {
    line(body, "D2 GUI Editor", 25., Color::WHITE);
    line(
        body,
        concat!(
            "v",
            env!("CARGO_PKG_VERSION"),
            "   ·   開發中原型   ·   Rust / Bevy / VUT / WebAssembly"
        ),
        13.,
        MUTED,
    );
    line(body, "工作室名稱還在想", 16., BLUE);
    heading(body, "為什麼做這個編輯器？");
    line(
        body,
        "以前用 draw.io 畫架構圖，我常把時間花在對齊方塊、拉直連線。D2 幫我省下了排版時間，但我還是常常停下來查樣式語法。",
        14.,
        BODY,
    );
    line(
        body,
        "所以我做了這個工具。你可以先在畫布上畫出關係，再對照 D2 Source Code 學語法，把最後的排版交給 D2。",
        14.,
        BODY,
    );

    heading(body, "畫布與工具列");
    tool(
        body,
        include_str!("toolbar/icons/square-plus.svg"),
        "新增圖形或文字。點選畫布上的圖形或連線，就能在編輯器修改樣式或刪除。使用 Parent Container 可建立巢狀容器。",
    );
    tool(
        body,
        include_str!("toolbar/icons/workflow.svg"),
        "依序點選圖形建立連線，按 Esc 或滑鼠右鍵完成。綠框表示可以連線，紅框表示目前的 Grid 排版不允許連線。",
    );
    line(
        body,
        "遇到重疊的連線時，將滑鼠移到選單中的各個選項，畫布會亮起對應的路徑與圖形。",
        14.,
        BODY,
    );
    tool(
        body,
        include_str!("toolbar/icons/trash-2.svg"),
        "點垃圾桶後可連續點選圖形或連線刪除。紅色標示目前目標，刪除圖形也會移除相關連線。按 Esc、滑鼠右鍵或再點垃圾桶退出。",
    );
    tool(
        body,
        include_str!("toolbar/icons/undo-2.svg"),
        "復原用 Ctrl + Z，重做用 Ctrl + Shift + Z。Mac 請用 Command 代替 Ctrl。",
    );
    tool(
        body,
        include_str!("toolbar/icons/layout-dashboard.svg"),
        "選擇排版方式。滑鼠停在工具列圖示上可查看功能與目前設定。拖曳圖形只改變畫布位置，SVG 由 D2 自動排版。",
    );

    heading(body, "原始碼、預覽與儲存");
    tool(
        body,
        include_str!("toolbar/icons/file-input.svg"),
        "貼上 D2 原始碼匯入。匯入會取代目前畫布，可解析基本圖形、容器、連線、文字、類別與資料表。部分進階語法無法保留。",
    );
    line(
        body,
        "直接編輯 D2 Source Code 會更新 2D SVG 預覽，畫布不會同步重建。再次編輯畫布可能覆蓋手寫內容，請先備份。",
        14.,
        BODY,
    );
    line(
        body,
        "在 2D SVG 按 Download SVG 匯出。若編譯失敗，請依預覽區的錯誤訊息修正原始碼。",
        14.,
        BODY,
    );
    line(
        body,
        "網頁版會在這個瀏覽器自動儲存原始碼和圖形位置。清除網站資料會移除紀錄。D2 在瀏覽器內編譯，使用外部圖示時可能會向來源或代理伺服器發出請求。",
        13.,
        MUTED,
    );

    heading(body, "專案與授權");
    link(body, "繪圖引擎　D2 Language", "https://d2lang.com");
    licenses(body);
    footer(body);
}

#[derive(Component)]
struct AboutFooter;

fn footer(body: &mut ChildSpawnerCommands) {
    body.spawn((
        AboutFooter,
        Node {
            justify_content: JustifyContent::Center,
            flex_shrink: 0.,
            margin: UiRect::top(Val::Px(4.)),
            ..default()
        },
    ))
    .with_children(|row| {
        for (label, studio) in [
            ("Powered by ", false),
            ("工作室名稱還在想", true),
            (" • © 2026 All Rights Reserved", false),
        ] {
            let mut part = row.spawn((
                Text::new(label),
                TextLayout::no_wrap(),
                TextFont {
                    font_size: FontSize::Px(12.),
                    ..default()
                },
                TextColor(if studio { BLUE } else { MUTED }),
                Node {
                    flex_shrink: 0.,
                    ..default()
                },
            ));
            if studio {
                #[cfg(target_arch = "wasm32")]
                part.observe(|click: On<PointerClick>| {
                    open_link(click, "https://github.com/tbdstudio-dev/d2gui")
                });
            } else {
                part.insert(Pickable::IGNORE);
            }
        }
    });
}

fn fit_footer(
    mut footer: Query<(&ComputedNode, &Children, &mut UiTransform), With<AboutFooter>>,
    nodes: Query<&ComputedNode>,
) {
    for (row, children, mut transform) in &mut footer {
        let width: f32 = children
            .iter()
            .filter_map(|id| nodes.get(id).ok())
            .map(|n| n.size().x)
            .sum();
        if width > 0. {
            let scale = Vec2::splat((row.size().x / width).min(1.));
            if transform.scale != scale {
                transform.scale = scale;
            }
        }
    }
}

const NOTICES: &[(&str, &str)] = &[
    (
        "Lucide 0.468.0  ·  ISC",
        include_str!("toolbar/icons/LICENSE"),
    ),
    (
        "Feather  ·  MIT  ·  trash-2",
        include_str!("about/licenses/Feather-MIT.txt"),
    ),
    (
        "D2.js 0.4.0-nightly.20261219.g1ade34301869  ·  MPL-2.0",
        include_str!("about/licenses/D2-MPL-2.0.txt"),
    ),
    (
        "Noto Sans TC  ·  SIL OFL 1.1",
        include_str!("about/licenses/NotoSansTC-OFL.txt"),
    ),
    (
        "Go  ·  BSD-3-Clause",
        include_str!("about/licenses/Go-BSD.txt"),
    ),
    (
        "Bevy 0.20.1  ·  MIT / Apache-2.0",
        include_str!("about/licenses/Bevy-MIT.txt"),
    ),
    (
        "VUT & vut-core 0.3.0  ·  MIT / Apache-2.0",
        include_str!("about/licenses/VUT-MIT.txt"),
    ),
    (
        "Parley 0.11.1  ·  MIT / Apache-2.0",
        include_str!("about/licenses/Parley-MIT.txt"),
    ),
];

fn disclosure(
    parent: &mut ChildSpawnerCommands,
    label: &'static str,
    build: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let mut button = parent.spawn(Node {
        flex_shrink: 0.,
        padding: UiRect::vertical(Val::Px(5.)),
        ..default()
    });
    let mut caption = Entity::PLACEHOLDER;
    button.with_children(|row| {
        caption = row
            .spawn((
                Text::new(format!("＋  {label}")),
                TextFont {
                    font_size: FontSize::Px(14.),
                    ..default()
                },
                TextColor(BLUE),
                TextLayout::linebreak(bevy::text::LineBreak::WordOrCharacter),
                Node {
                    min_width: Val::ZERO,
                    width: Val::Percent(100.),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .id();
    });
    let trigger = button.id();
    let details = parent
        .spawn(Node {
            display: Display::None,
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.,
            row_gap: Val::Px(6.),
            padding: UiRect::left(Val::Px(10.)),
            ..default()
        })
        .with_children(build)
        .id();
    parent.commands().entity(trigger).observe(
        move |mut click: On<PointerClick>,
              mut nodes: Query<&mut Node>,
              mut texts: Query<&mut Text>| {
            click.propagate(false);
            if click.button != PointerButton::Primary {
                return;
            }
            if let (Ok(mut node), Ok(mut text)) = (nodes.get_mut(details), texts.get_mut(caption)) {
                let open = node.display == Display::None;
                node.display = if open { Display::Flex } else { Display::None };
                text.0 = format!("{}  {label}", if open { "−" } else { "＋" });
            }
        },
    );
}

fn licenses(body: &mut ChildSpawnerCommands) {
    disclosure(body, "第三方授權  /  Third-party Licenses", |list| {
        line(
            list,
            "點選名稱查看授權原文。下方的授權清單另收錄 Rust 相依套件及 D2 隨附的第三方聲明。",
            13.,
            MUTED,
        );
        for &(title, notice) in NOTICES {
            disclosure(list, title, |section| {
                if title.starts_with("D2.js") {
                    line(
                        section,
                        "本網站使用的 D2 原始碼依 MPL 2.0 授權，可從下方連結取得對應版本。",
                        13.,
                        MUTED,
                    );
                    link(
                        section,
                        "D2 原始碼",
                        "https://github.com/d2lang/d2/tree/1ade34301869e5a1dde3f1cfbfdd780b0692145f",
                    );
                }
                line(section, notice, 13., BODY);
            });
        }
        link(
            list,
            "查看第三方授權清單（含 TinyGo 與 Rust 相依套件）",
            "THIRD_PARTY_LICENSES.txt",
        );
    });
}

fn link(parent: &mut ChildSpawnerCommands, label: &str, url: &'static str) {
    #[cfg(target_arch = "wasm32")]
    parent
        .spawn((Node {
            width: Val::Percent(100.),
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.,
            padding: UiRect::vertical(Val::Px(3.)),
            ..default()
        },))
        .with_children(|row| line(row, &format!("{label} ↗"), 14., BLUE))
        .observe(move |click: On<PointerClick>| open_link(click, url));
    #[cfg(not(target_arch = "wasm32"))]
    line(parent, &format!("{label}  {url}"), 14., BLUE);
}

#[cfg(target_arch = "wasm32")]
fn open_link(mut click: On<PointerClick>, url: &str) {
    click.propagate(false);
    if click.button == PointerButton::Primary
        && let Some(window) = web_sys::window()
    {
        let _ = window.open_with_url_and_target_and_features(url, "_blank", "noopener,noreferrer");
    }
}

fn scroll_about(
    mut wheel: MessageReader<MouseWheel>,
    content: Single<&ComputedNode, With<AboutContent>>,
    mut body: Query<(&RelativeCursorPosition, &ComputedNode, &mut ScrollPosition), With<AboutBody>>,
) {
    let Ok((cursor, node, mut scroll)) = body.single_mut() else {
        return;
    };
    // Limit scrolling to the laid-out column, excluding overflow from hidden notices.
    let max = ((content.size().y - node.size().y) * node.inverse_scale_factor()).max(0.);
    if node.size().y > 0. && scroll.y > max {
        scroll.y = max;
    }
    if !cursor.cursor_over() {
        wheel.clear();
        return;
    }
    for event in wheel.read() {
        let scale = match event.unit {
            MouseScrollUnit::Line => 32.,
            MouseScrollUnit::Pixel => 1.,
        };
        scroll.y = (scroll.y - event.y * scale).clamp(0., max);
    }
}

#[test]
fn license_sections_start_closed_and_toggle_independently() {
    use bevy::picking::{
        backend::HitData,
        events::Pointer,
        pointer::{Location, PointerId},
    };
    let mut world = World::new();
    let body = world.spawn_empty().id();
    world.commands().entity(body).with_children(licenses);
    world.flush();
    let click = |world: &mut World, entity| {
        let location = Location {
            target: bevy::camera::NormalizedRenderTarget::None {
                width: 1,
                height: 1,
            },
            position: Vec2::ZERO,
        };
        world.trigger(PointerClick {
            entity,
            pointer: Pointer::new(PointerId::Mouse, location),
            button: PointerButton::Primary,
            count: 1,
            hit: HitData::new(Entity::PLACEHOLDER, 0., None, None),
            duration: default(),
        });
    };
    let children = world.get::<Children>(body).unwrap();
    let (button, panel) = (children[0], children[1]);
    assert_eq!(world.get::<Node>(panel).unwrap().display, Display::None);
    click(&mut world, button);
    assert_eq!(world.get::<Node>(panel).unwrap().display, Display::Flex);
    for (i, (_, notice)) in NOTICES.iter().enumerate() {
        let rows = world.get::<Children>(panel).unwrap();
        let (header, details) = (rows[1 + i * 2], rows[2 + i * 2]);
        assert_eq!(world.get::<Node>(details).unwrap().display, Display::None);
        click(&mut world, header);
        assert_eq!(world.get::<Node>(details).unwrap().display, Display::Flex);
        let text = *world.get::<Children>(details).unwrap().last().unwrap();
        assert_eq!(world.get::<Text>(text).unwrap().0, *notice);
        click(&mut world, header);
        assert_eq!(world.get::<Node>(details).unwrap().display, Display::None);
    }
    click(&mut world, button);
    assert_eq!(world.get::<Node>(panel).unwrap().display, Display::None);
}
