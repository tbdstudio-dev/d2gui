use bevy::picking::events::PointerDrag;
use bevy::prelude::*;
use bevy::text::FontSize;
use vut::{
    AnimatedVector, AnimatedVectorView, BodyText, Column, HasModifier, VutEnvironment, Widget,
    docking::window::SubWindow, vut,
};

const INITIAL_WIN_W: f32 = 524.0;
const INITIAL_WIN_H: f32 = 576.0;
const MIN_WIN_W: f32 = 300.0;
const MIN_WIN_H: f32 = 320.0;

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

    format!(
        r#"<svg xmlns="http://w3.org" viewBox="{vb_x} {vb_y} {vb_w} {vb_h}">{paths_done}</svg>"#
    )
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
        .left(Val::Px(310.0))
        .top(Val::Px(76.0))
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
    win_q: Query<&ComputedNode, (With<D2SvgWindow>, Changed<ComputedNode>)>,
    mut slot_q: Query<(&D2SvgViewportSlot, &mut Node)>,
    mut vec_q: Query<
        &mut Node,
        (
            With<D2SvgVectorNode>,
            Without<D2SvgViewportSlot>,
            Without<D2SvgTextNode>,
        ),
    >,
    mut text_q: Query<(&D2SvgTextNode, &mut Node, &mut TextFont), Without<D2SvgViewportSlot>>,
) {
    let Ok(win_computed) = win_q.single() else {
        return;
    };

    let win_logical = win_computed.size() * win_computed.inverse_scale_factor();
    let vp_w = (win_logical.x - 24.0).max(100.0);
    let vp_h = (win_logical.y - 76.0).max(100.0);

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

    for mut v_node in &mut vec_q {
        v_node.left = Val::Px(offset_x);
        v_node.top = Val::Px(offset_y);
        v_node.width = Val::Px(scaled_w);
        v_node.height = Val::Px(scaled_h);
    }

    for (item, mut t_node, mut t_font) in &mut text_q {
        let size = item.orig_font_size * scale;
        let box_w = 120.0 * scale;
        let cx = offset_x + (item.orig_x - slot.vb_x) * scale;
        let cy = offset_y + (item.orig_y - slot.vb_y) * scale;
        t_node.width = Val::Px(box_w);
        t_node.left = Val::Px(cx - box_w * 0.5);
        t_node.top = Val::Px(cy - size * 0.8);
        t_font.font_size = FontSize::Px(size);
    }
}

/// 供外部（例如 d2_source_code.rs）在編譯出新 SVG 時，即時重繪 2D SVG 視窗內容
pub fn rebuild_d2_svg_stage(
    commands: &mut Commands,
    stage_entity: Entity,
    slot: &mut D2SvgViewportSlot,
    slot_node: &Node,
    children_q: &Query<&Children>,
    svg_str: &str,
) {
    // 1. 解析新 SVG，若語法不完整導致解析失敗則保留舊畫面、不 panic
    let smil_svg = d2_dash_svg_to_smil(svg_str);
    let Ok(vector) = AnimatedVector::from_svg_str(&smil_svg) else {
        return;
    };
    let (vb_x, vb_y, vb_w, vb_h) = inner_viewbox(svg_str);
    let texts = extract_svg_texts(svg_str);

    // 2. 更新 viewBox 資訊，讓視窗縮放系統 (sync_d2_svg_on_window_resize) 也能抓到最新比例
    slot.vb_x = vb_x;
    slot.vb_y = vb_y;
    slot.vb_w = vb_w;
    slot.vb_h = vb_h;

    // 3. 清除舞台內舊的向量與文字子節點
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

    // 5. 生成新的 AnimatedVectorView 與文字節點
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
            let box_w = 120.0 * scale;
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
                    width: Val::Px(box_w),
                    left: Val::Px(cx - box_w * 0.5),
                    top: Val::Px(cy - size * 0.8),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        }
    });
}
