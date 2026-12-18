mod d2_tool;
pub mod svg_img;
use crate::ui::UiRootEntity;
use bevy::prelude::*;
use bevy::text::FontSize;
use svg_img::{IconFetchChannel, poll_fetched_d2_icons};
use vut::{
    AnimatedVector, AnimatedVectorView, Column, HasModifier, VutEnvironment, Widget,
    docking::window::SubWindow, vut,
};

const INITIAL_WIN_W: f32 = 524.0;
const INITIAL_WIN_H: f32 = 576.0;

#[derive(Event)]
pub struct ToggleD2SvgWindow;

pub struct SvgImgPlugin;

impl Plugin for SvgImgPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<IconFetchChannel>()
            .add_systems(Startup, init_svg_img_window)
            .add_plugins((d2_tool::D2Plugin,))
            .add_systems(Update, poll_fetched_d2_icons)
            .add_observer(on_toggle_d2_svg_window);
    }
}

fn init_svg_img_window(mut commands: Commands, ui_root: Res<UiRootEntity>) {
    let env = VutEnvironment::default();
    let drag_boundary = ui_root.0;

    commands.entity(drag_boundary).with_children(|root| {
        spawn_d2_svg_window(root, &env, drag_boundary);
    });
}

#[derive(Component)]
pub struct D2SvgWindow;

#[derive(Component)]
pub struct D2SvgViewportSlot {
    pub vb_x: f32,
    pub vb_y: f32,
    pub vb_w: f32,
    pub vb_h: f32,
}

#[derive(Component)]
pub struct D2SvgVectorNode;

#[derive(Component)]
pub struct D2SvgTextNode {
    pub orig_x: f32,
    pub orig_y: f32,
    pub orig_font_size: f32,
}

pub struct SvgText {
    pub x: f32,
    pub y: f32,
    pub font_size: f32,
    pub content: String,
}

fn attr_str<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(r#"{name}=""#);
    tag.split(&key).nth(1)?.split('"').next()
}

fn attr_f32(tag: &str, name: &str) -> Option<f32> {
    attr_str(tag, name)?.trim().parse().ok()
}

fn style_val<'a>(style: &'a str, prop: &str) -> Option<&'a str> {
    style.split(';').find_map(|decl| {
        let (k, v) = decl.split_once(':')?;
        k.trim().eq_ignore_ascii_case(prop).then_some(v.trim())
    })
}

fn inner_viewbox(svg: &str) -> (f32, f32, f32, f32) {
    let slice = svg
        .find(r#"<svg class="d2-svg""#)
        .map(|i| &svg[i..])
        .unwrap_or(svg);
    slice
        .split(r#"viewBox=""#)
        .nth(1)
        .and_then(|s| s.split('"').next())
        .map(|vb| {
            let nums: Vec<f32> = vb
                .split_whitespace()
                .filter_map(|v| v.parse().ok())
                .collect();
            if nums.len() == 4 {
                (nums[0], nums[1], nums[2], nums[3])
            } else {
                (-101.0, -101.0, 415.0, 766.0)
            }
        })
        .unwrap_or((-101.0, -101.0, 415.0, 766.0))
}

fn extract_svg_texts(svg: &str) -> Vec<SvgText> {
    let mut out = Vec::new();
    let mut rest = svg;
    while let Some(idx) = rest.find("<text") {
        let after = &rest[idx..];
        let Some(open_end) = after.find('>') else {
            break;
        };
        let open = &after[..open_end];
        let body = &after[open_end + 1..];
        let Some(close) = body.find("</text>") else {
            break;
        };
        let content = body[..close].trim().to_string();
        let style = attr_str(open, "style").unwrap_or("");
        let font_size = attr_f32(open, "font-size")
            .or_else(|| {
                style_val(style, "font-size").and_then(|v| v.trim_end_matches("px").parse().ok())
            })
            .unwrap_or(16.0);

        if let (Some(x), Some(y)) = (attr_f32(open, "x"), attr_f32(open, "y")) {
            out.push(SvgText {
                x,
                y,
                font_size,
                content,
            });
        }
        rest = &body[close + "</text>".len()..];
    }
    out
}

fn strip_tag_block(svg: &str, tag: &str) -> String {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(start) = rest.find(&open) {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        if let Some(end) = after.find(&close) {
            rest = &after[end + close.len()..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}
fn d2_dash_svg_to_smil(svg: &str) -> String {
    let (vb_x, vb_y, vb_w, vb_h) = inner_viewbox(svg);

    let inner = if let Some(pos) = svg.find(r#"<svg class="d2-svg""#) {
        let after = &svg[pos..];
        let body_start = after.find('>').map(|i| i + 1).unwrap_or(0);
        let body = &after[body_start..];
        if let Some(last_close) = body.rfind("</svg>") {
            let trimmed = &body[..last_close];
            trimmed
                .rfind("</svg>")
                .map(|i| &trimmed[..i])
                .unwrap_or(trimmed)
        } else {
            body
        }
    } else {
        svg
    };

    let cleaned = strip_tag_block(inner, "style");
    let cleaned = strip_tag_block(&cleaned, "mask");
    let mut no_mask = String::with_capacity(cleaned.len());
    let mut rest = cleaned.as_str();
    while let Some(m) = rest.find(r#" mask="url("#) {
        no_mask.push_str(&rest[..m]);
        let after = &rest[m + 1..];
        if let Some(end_q) = after[r#"mask="url("#.len()..].find('"') {
            rest = &after[r#"mask="url("#.len() + end_q + 1..];
        } else {
            rest = after;
            break;
        }
    }
    no_mask.push_str(rest);

    let mut paths_done = String::with_capacity(no_mask.len() + 512);
    let mut cur = no_mask.as_str();
    while let Some(idx) = cur.find("<path ") {
        paths_done.push_str(&cur[..idx]);
        let after = &cur[idx..];
        let Some(end) = after.find("/>") else {
            paths_done.push_str(after);
            cur = "";
            break;
        };
        let tag = &after[..end];
        let style = attr_str(tag, "style").unwrap_or("");
        if let Some(dasharray) = style_val(style, "stroke-dasharray") {
            let clean_dash = dasharray.replace(',', " ");
            let from: f32 = style_val(style, "stroke-dashoffset")
                .and_then(|v| v.parse().ok())
                .unwrap_or(-14.0);
            let dur = style_val(style, "animation")
                .and_then(|a| a.split_whitespace().find(|tok| tok.ends_with('s')))
                .unwrap_or("1s");
            paths_done.push_str(&format!(
                r#"{tag} stroke-dasharray="{clean_dash}" stroke-dashoffset="0"><animate attributeName="stroke-dashoffset" from="0" to="{from}" dur="{dur}" repeatCount="indefinite" /></path>"#
            ));
        } else {
            paths_done.push_str(&after[..end + 2]);
        }
        cur = &after[end + 2..];
    }
    paths_done.push_str(cur);

    let out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb_x} {vb_y} {vb_w} {vb_h}">{paths_done}</svg>"#
    );
    expand_d2_arrow_markers(&out)
}

/// 將 D2 連線上的 marker-end / marker-start 箭頭展開為實體 <polygon> 三角形（解決 vello_svg 不渲染 <marker> 的問題）
fn expand_d2_arrow_markers(svg: &str) -> String {
    let mut arrows_svg = String::new();

    for segment in svg.split("<path ") {
        let Some(end_idx) = segment.find('>') else {
            continue;
        };
        let attrs = &segment[..end_idx];

        let has_end = attrs.contains("marker-end=");
        let has_start = attrs.contains("marker-start=");
        if !has_end && !has_start {
            continue;
        }

        let Some(d) = extract_attr(attrs, "d") else {
            continue;
        };
        let stroke = extract_attr(attrs, "stroke").unwrap_or("#0A0F25");

        let pts = parse_path_points(d);
        if pts.len() < 2 {
            continue;
        }

        // 終點箭頭（marker-end）：沿著最後一段線的方向在終點畫三角形
        if has_end {
            let p_end = pts[pts.len() - 1];
            let p_prev = pts[pts.len() - 2];
            let angle_deg = (p_end.y - p_prev.y).atan2(p_end.x - p_prev.x).to_degrees();
            arrows_svg.push_str(&format!(
                r#"<polygon points="0,0 -10,-4.5 -10,4.5" fill="{stroke}" transform="translate({:.2},{:.2}) rotate({:.2})" />"#,
                p_end.x, p_end.y, angle_deg
            ));
        }

        // 起點反向箭頭（marker-start，雙向線 <-> 時會用到）
        if has_start {
            let p_start = pts[0];
            let p_next = pts[1];
            let angle_deg = (p_start.y - p_next.y)
                .atan2(p_start.x - p_next.x)
                .to_degrees();
            arrows_svg.push_str(&format!(
                r#"<polygon points="0,0 -10,-4.5 -10,4.5" fill="{stroke}" transform="translate({:.2},{:.2}) rotate({:.2})" />"#,
                p_start.x, p_start.y, angle_deg
            ));
        }
    }

    if arrows_svg.is_empty() {
        return svg.to_string();
    }

    // 把實體箭頭三角形插入在最內層 </svg> 之前
    if let Some(pos) = svg.rfind("</svg>") {
        let mut result = String::with_capacity(svg.len() + arrows_svg.len());
        result.push_str(&svg[..pos]);
        result.push_str(&arrows_svg);
        result.push_str(&svg[pos..]);
        result
    } else {
        svg.to_string()
    }
}

fn extract_attr<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(r#"{name}=""#);
    let start = attrs.find(&key)? + key.len();
    let end = attrs[start..].find('"')? + start;
    Some(&attrs[start..end])
}

/// 從 SVG path 的 d 屬性中提取所有控制點座標 (M / L / C / Q / S)
fn parse_path_points(d: &str) -> Vec<Vec2> {
    let cleaned: String = d
        .chars()
        .map(|c| {
            if c.is_ascii_alphabetic() || c == ',' {
                ' '
            } else {
                c
            }
        })
        .collect();

    let nums: Vec<f32> = cleaned
        .split_whitespace()
        .filter_map(|s| s.parse::<f32>().ok())
        .collect();

    nums.chunks_exact(2)
        .map(|pair| Vec2::new(pair[0], pair[1]))
        .collect()
}

pub fn spawn_d2_svg_window(
    root: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    drag_boundary: Entity,
) {
    let vp_w = INITIAL_WIN_W - 24.0;
    let vp_h = INITIAL_WIN_H - 76.0;

    let entity = SubWindow::new("2D SVG", drag_boundary)
        .frosted(true)
        .state_key("win_d2_svg")
        .absolute()
        .right(Val::Px(24.0))
        .top(Val::Px(500.0))
        .width(Val::Px(INITIAL_WIN_W))
        .height(Val::Px(INITIAL_WIN_H))
        .flex_grow(0.0)
        .children((vut! {
            Column { pad_rem: 0.75, gap_rem: 0.5 }
        },))
        .spawn(root, env);

    root.commands()
        .entity(entity)
        .insert((ZIndex(20), D2SvgWindow));

    // 只建立空白的舞台容器，等待 D2 Source Code 第一次編譯完自動填入
    root.commands().entity(entity).with_children(|win| {
        win.spawn((
            D2SvgViewportSlot {
                vb_x: 0.0,
                vb_y: 0.0,
                vb_w: 1.0,
                vb_h: 1.0,
            },
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(12.0),
                top: Val::Px(46.0),
                width: Val::Px(vp_w),
                height: Val::Px(vp_h),
                overflow: Overflow::clip(),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::WHITE),
            Pickable::IGNORE,
        ));
    });
}

/// 反應式系統：監聽 SubWindow 的 ComputedNode 尺寸變化，自動等比例縮放並置中內部 SVG 與文字
pub fn sync_d2_svg_on_window_resize(
    win_q: Query<&Node, (With<D2SvgWindow>, Changed<Node>)>,
    mut slot_q: Query<(&D2SvgViewportSlot, &mut Node), Without<D2SvgWindow>>,
    mut vec_q: Query<
        &mut Node,
        (
            With<D2SvgVectorNode>,
            Without<D2SvgWindow>,
            Without<D2SvgViewportSlot>,
        ),
    >,
    mut text_q: Query<
        (&D2SvgTextNode, &mut Node, &mut TextFont),
        (
            Without<D2SvgWindow>,
            Without<D2SvgViewportSlot>,
            Without<D2SvgVectorNode>,
        ),
    >,
    mut icon_q: Query<
        (&svg_img::D2SvgIconSlot, &mut Node),
        (
            Without<D2SvgWindow>,
            Without<D2SvgViewportSlot>,
            Without<D2SvgVectorNode>,
            Without<D2SvgTextNode>,
        ),
    >,
) {
    let Ok(win_node) = win_q.single() else {
        return;
    };
    let (Val::Px(win_w), Val::Px(win_h)) = (win_node.width, win_node.height) else {
        return;
    };

    let vp_w = (win_w - 24.0).max(40.0);
    let vp_h = (win_h - 76.0).max(40.0);

    let Ok((slot, mut slot_node)) = slot_q.single_mut() else {
        return;
    };
    slot_node.width = Val::Px(vp_w);
    slot_node.height = Val::Px(vp_h);

    let scale = (vp_w / slot.vb_w.max(1.0)).min(vp_h / slot.vb_h.max(1.0));
    let scaled_w = slot.vb_w * scale;
    let scaled_h = slot.vb_h * scale;
    let offset_x = (vp_w - scaled_w) * 0.5;
    let offset_y = (vp_h - scaled_h) * 0.5;

    for mut vec_node in &mut vec_q {
        vec_node.left = Val::Px(offset_x);
        vec_node.top = Val::Px(offset_y);
        vec_node.width = Val::Px(scaled_w);
        vec_node.height = Val::Px(scaled_h);
    }

    for (t, mut t_node, mut t_font) in &mut text_q {
        let size = t.orig_font_size * scale;
        let shape_w = 120.0 * scale;
        let cx = offset_x + (t.orig_x - slot.vb_x) * scale;
        let cy = offset_y + (t.orig_y - slot.vb_y) * scale;
        t_font.font_size = FontSize::Px(size);
        t_node.width = Val::Px(shape_w);
        t_node.left = Val::Px(cx - shape_w * 0.5);
        t_node.top = Val::Px(cy - size * 0.8);
    }

    // 新增：讓所有外部 Icon 跟著視窗等比例縮放與位移
    for (icon, mut icon_node) in &mut icon_q {
        icon_node.left = Val::Px(offset_x + (icon.orig_x - slot.vb_x) * scale);
        icon_node.top = Val::Px(offset_y + (icon.orig_y - slot.vb_y) * scale);
        icon_node.width = Val::Px(icon.orig_w * scale);
        icon_node.height = Val::Px(icon.orig_h * scale);
    }
}

/// 供外部（例如 d2_source_code.rs）在編譯出新 SVG 時，即時重繪 2D SVG 視窗內容
pub fn rebuild_d2_svg_stage(
    commands: &mut Commands,
    stage_entity: Entity,
    slot: &mut D2SvgViewportSlot,
    slot_node: &Node,
    children_q: &Query<&Children>,
    icon_channel: &svg_img::IconFetchChannel,
    svg_str: &str,
) {
    // 1. 解析新 SVG（包含 SMIL 動畫與展開實體箭頭），語法不完整時保留舊畫面
    let smil_svg = d2_dash_svg_to_smil(svg_str);
    let Ok(vector) = AnimatedVector::from_svg_str(&smil_svg) else {
        return;
    };
    let (vb_x, vb_y, vb_w, vb_h) = inner_viewbox(svg_str);
    let texts = extract_svg_texts(svg_str);
    let imgs = svg_img::extract_svg_images(svg_str);

    // 2. 更新 viewBox 資訊
    slot.vb_x = vb_x;
    slot.vb_y = vb_y;
    slot.vb_w = vb_w;
    slot.vb_h = vb_h;

    // 3. 清除舞台內舊的向量、文字與圖示子節點
    if let Ok(children) = children_q.get(stage_entity) {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
    }

    // 4. 計算目前視窗內的等比例縮放尺寸
    let vp_w = match slot_node.width {
        Val::Px(w) => w,
        _ => INITIAL_WIN_W - 24.0,
    };
    let vp_h = match slot_node.height {
        Val::Px(h) => h,
        _ => INITIAL_WIN_H - 76.0,
    };
    let scale = (vp_w / vb_w.max(1.0)).min(vp_h / vb_h.max(1.0));
    let scaled_w = vb_w * scale;
    let scaled_h = vb_h * scale;
    let offset_x = (vp_w - scaled_w) * 0.5;
    let offset_y = (vp_h - scaled_h) * 0.5;

    let env = VutEnvironment::default();

    // 5. 生成新的向量底圖、文字節點與非同步遠端圖示佔位槽
    commands.entity(stage_entity).with_children(|stage| {
        let vec_entity = AnimatedVectorView::new(vector)
            .width(scaled_w)
            .height(scaled_h)
            .spawn(stage, &env);

        stage.commands().entity(vec_entity).insert((
            D2SvgVectorNode,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(offset_x),
                top: Val::Px(offset_y),
                width: Val::Px(scaled_w),
                height: Val::Px(scaled_h),
                ..default()
            },
            Pickable::IGNORE,
        ));

        for t in texts {
            let size = t.font_size * scale;
            let shape_w = 120.0 * scale;
            let cx = offset_x + (t.x - vb_x) * scale;
            let cy = offset_y + (t.y - vb_y) * scale;
            stage.spawn((
                D2SvgTextNode {
                    orig_x: t.x,
                    orig_y: t.y,
                    orig_font_size: t.font_size,
                },
                Text::new(t.content),
                TextFont {
                    font_size: FontSize::Px(size),
                    ..default()
                },
                TextColor(Color::srgb_u8(0x0A, 0x0F, 0x25)),
                TextLayout::justify(Justify::Center),
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(shape_w),
                    left: Val::Px(cx - shape_w * 0.5),
                    top: Val::Px(cy - size * 0.8),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        }

        // 抓取並渲染 D2 裡面的 icon: https://...
        svg_img::spawn_svg_icon_slots(
            stage,
            icon_channel,
            imgs,
            vb_x,
            vb_y,
            offset_x,
            offset_y,
            scale,
        );
    });
}

fn on_toggle_d2_svg_window(
    _trigger: On<ToggleD2SvgWindow>,
    mut commands: Commands,
    win_q: Query<Entity, With<D2SvgWindow>>,
    ui_root: Res<UiRootEntity>,
) {
    if let Ok(win_entity) = win_q.single() {
        commands.entity(win_entity).despawn();
    } else {
        let env = VutEnvironment::default();
        commands.entity(ui_root.0).with_children(|root| {
            spawn_d2_svg_window(root, &env, ui_root.0);
        });
    }
}
