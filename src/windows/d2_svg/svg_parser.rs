use bevy::{
    math::Vec2,
    prelude::{Color, Srgba},
};
use std::collections::HashMap;

pub(super) struct SvgText {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) font_size: f32,
    pub(super) content: String,
    pub(super) anchor_offset: f32,
    pub(super) color: Color,
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) underline: bool,
}

fn attr_str<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(r#"{name}=""#);
    // A search for d="..." must not match id="..." or marker-end="...".
    let (offset, _) = tag
        .match_indices(&key)
        .find(|(i, _)| *i == 0 || tag.as_bytes()[i - 1].is_ascii_whitespace())?;
    tag[offset + key.len()..].split('"').next()
}

fn style_val<'a>(style: &'a str, prop: &str) -> Option<&'a str> {
    style.split(';').find_map(|decl| {
        let (k, v) = decl.split_once(':')?;
        k.trim().eq_ignore_ascii_case(prop).then_some(v.trim())
    })
}

// D2 may add a generated class before d2-svg. Locate the complete diagram
// rather than stopping at the first closing tag inside a Markdown viewport.
pub(super) fn diagram_svg<'a>(doc: &roxmltree::Document<'a>) -> &'a str {
    let diagram = doc
        .descendants()
        .find(|node| {
            node.has_tag_name("svg")
                && node
                    .attribute("class")
                    .is_some_and(|classes| classes.split_whitespace().any(|c| c == "d2-svg"))
        })
        .unwrap_or_else(|| doc.root_element());
    &doc.input_text()[diagram.range()]
}

pub(super) fn inner_viewbox(svg: &str) -> (f32, f32, f32, f32) {
    svg.split(r#"viewBox=""#)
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

pub(super) fn extract_svg_texts(doc: &roxmltree::Document<'_>) -> Vec<SvgText> {
    let (css_fills, _) = parse_d2_css_colors(doc.input_text());
    let mut out = Vec::new();

    for node in doc.descendants().filter(|n| n.has_tag_name("text")) {
        let offset =
            node.ancestors()
                .filter(|n| n.has_tag_name("svg"))
                .fold(Vec2::ZERO, |pos, n| {
                    pos + Vec2::new(
                        n.attribute("x").and_then(|v| v.parse().ok()).unwrap_or(0.),
                        n.attribute("y").and_then(|v| v.parse().ok()).unwrap_or(0.),
                    )
                });
        let style = node.attribute("style").unwrap_or("");
        let font_size = node
            .attribute("font-size")
            .or_else(|| style_val(style, "font-size"))
            .and_then(|v| v.trim_end_matches("px").parse().ok())
            .unwrap_or(16.);
        let class = node.attribute("class").unwrap_or("");
        let bold = class.contains("-bold") || class.contains("-semibold");
        let italic = class.contains("-italic");
        let underline = class.contains("text-underline")
            || node.attribute("text-decoration") == Some("underline");
        let anchor_offset =
            match style_val(style, "text-anchor").or_else(|| node.attribute("text-anchor")) {
                Some("middle") => -50.,
                Some("end") => -100.,
                _ => 0.,
            };
        let color = style_val(style, "fill")
            .or_else(|| node.attribute("fill"))
            .or_else(|| {
                class
                    .split_whitespace()
                    .find_map(|token| css_fills.get(token).map(String::as_str))
            })
            .and_then(|v| Srgba::hex(v).ok())
            .map(Color::Srgba)
            .unwrap_or(Color::srgb_u8(0x0A, 0x0F, 0x25));
        let Some(x) = node.attribute("x").and_then(|v| v.parse::<f32>().ok()) else {
            continue;
        };
        let Some(mut y) = node.attribute("y").and_then(|v| v.parse::<f32>().ok()) else {
            continue;
        };
        for part in node
            .children()
            .filter(|n| n.is_text() || n.has_tag_name("tspan"))
        {
            let content = part.text().unwrap_or("");
            y += part
                .attribute("dy")
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(0.);
            if content.trim().is_empty() {
                continue;
            }
            let x = part
                .attribute("x")
                .and_then(|v| v.parse().ok())
                .unwrap_or(x);
            out.push(SvgText {
                x: x + offset.x,
                y: y + offset.y,
                anchor_offset,
                bold,
                italic,
                underline,
                color,
                font_size,
                content: content.to_owned(),
            });
        }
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

fn parse_d2_css_colors(svg: &str) -> (HashMap<String, String>, HashMap<String, String>) {
    let mut fills = HashMap::new();
    let mut strokes = HashMap::new();
    let mut rest = svg;
    while let Some(s) = rest.find("<style") {
        let after = &rest[s..];
        let Some(open_end) = after.find('>') else {
            break;
        };
        let body = &after[open_end + 1..];
        let Some(close) = body.find("</style>") else {
            break;
        };
        let css = &body[..close];

        for rule in css.split('}') {
            let Some((selector, decls)) = rule.split_once('{') else {
                continue;
            };
            for sel in selector.split(',') {
                let last_token = sel.split_whitespace().last().unwrap_or("").trim();
                if let Some(name) = last_token.strip_prefix('.') {
                    if name.starts_with("fill-") {
                        if let Some(val) = style_val(decls, "fill") {
                            if !val.starts_with("url(") {
                                fills.insert(name.to_string(), val.to_string());
                            }
                        }
                    } else if name.starts_with("stroke-") {
                        if let Some(val) = style_val(decls, "stroke") {
                            strokes.insert(name.to_string(), val.to_string());
                        }
                    }
                }
            }
        }
        rest = &body[close + "</style>".len()..];
    }
    (fills, strokes)
}

fn fix_element_colors(
    raw_tag: &str,
    tag_kind: &str,
    css_fills: &HashMap<String, String>,
    css_strokes: &HashMap<String, String>,
) -> String {
    let style = attr_str(raw_tag, "style").unwrap_or("");
    let class_attr = attr_str(raw_tag, "class").unwrap_or("");
    let orig_fill = attr_str(raw_tag, "fill").unwrap_or("");

    let resolved_fill = class_attr
        .split_whitespace()
        .find_map(|c| css_fills.get(c))
        .map(|s| s.as_str());

    let resolved_stroke = class_attr
        .split_whitespace()
        .find_map(|c| css_strokes.get(c))
        .map(|s| s.as_str());

    // Preserve explicit D2 paints, including black and paths with no theme class.
    let fill = style_val(style, "fill").unwrap_or(orig_fill);
    let sketch_overlay = class_attr.contains("sketch-overlay");
    let target_fill = if fill.starts_with("url(") || sketch_overlay {
        Some("none")
    } else if !fill.is_empty() {
        (fill != orig_fill).then_some(fill)
    } else {
        resolved_fill.or((tag_kind == "path").then_some("none"))
    };

    // D2 draws the actual outline on a separate rough path. The texture
    // overlay must not inherit a parent group's solid stroke across dash gaps.
    let target_stroke = if sketch_overlay {
        Some("none")
    } else {
        resolved_stroke
    };

    let mut out = raw_tag.to_string();

    if let Some(new_fill) = target_fill {
        let mut stripped = String::with_capacity(out.len());
        let mut r = out.as_str();
        while let Some(f_pos) = r.find(r#" fill=""#) {
            stripped.push_str(&r[..f_pos]);
            let after_f = &r[f_pos + r#" fill=""#.len()..];
            if let Some(q_end) = after_f.find('"') {
                r = &after_f[q_end + 1..];
            } else {
                r = "";
                break;
            }
        }
        stripped.push_str(r);
        out = format!(r#"{stripped} fill="{new_fill}""#);
    }

    if let Some(new_stroke) = target_stroke {
        let mut stripped = String::with_capacity(out.len());
        let mut r = out.as_str();
        while let Some(s_pos) = r.find(r#" stroke=""#) {
            stripped.push_str(&r[..s_pos]);
            let after_s = &r[s_pos + r#" stroke=""#.len()..];
            if let Some(q_end) = after_s.find('"') {
                r = &after_s[q_end + 1..];
            } else {
                r = "";
                break;
            }
        }
        stripped.push_str(r);
        if !stripped.contains("stroke-width=") {
            out = format!(r#"{stripped} stroke="{new_stroke}" stroke-width="2""#);
        } else {
            out = format!(r#"{stripped} stroke="{new_stroke}""#);
        }
    }

    out
}

pub(super) fn d2_dash_svg_to_smil(svg: &str) -> String {
    let (vb_x, vb_y, vb_w, vb_h) = inner_viewbox(svg);
    let (css_fills, css_strokes) = parse_d2_css_colors(svg);

    let inner = svg
        .split_once('>')
        .and_then(|(_, body)| body.rsplit_once("</svg>"))
        .map_or(svg, |(inner, _)| inner);
    let cleaned = strip_tag_block(inner, "style");
    let cleaned = strip_tag_block(&cleaned, "mask");
    let cleaned = strip_tag_block(&cleaned, "pattern");
    // Arrowheads are drawn explicitly in the preview. Omit the templates.
    let cleaned = strip_tag_block(&cleaned, "marker");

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

    let mut elements_done = no_mask;
    for tag_name in ["g", "rect", "circle", "ellipse", "polygon"] {
        let open_pat = format!("<{tag_name} ");
        let mut buf = String::with_capacity(elements_done.len());
        let mut cur = elements_done.as_str();
        while let Some(idx) = cur.find(&open_pat) {
            buf.push_str(&cur[..idx]);
            let after = &cur[idx..];
            let Some(gt) = after.find('>') else {
                buf.push_str(after);
                cur = "";
                break;
            };
            let is_self_closing = after[..gt].ends_with('/');
            let raw_tag = if is_self_closing {
                &after[..gt - 1]
            } else {
                &after[..gt]
            };
            let fixed = fix_element_colors(raw_tag, tag_name, &css_fills, &css_strokes);
            if is_self_closing {
                buf.push_str(&format!("{fixed}/>"));
            } else {
                buf.push_str(&format!("{fixed}>"));
            }
            cur = &after[gt + 1..];
        }
        buf.push_str(cur);
        elements_done = buf;
    }

    let mut paths_done = String::with_capacity(elements_done.len() + 512);
    let mut cur = elements_done.as_str();
    while let Some(idx) = cur.find("<path ") {
        paths_done.push_str(&cur[..idx]);
        let after = &cur[idx..];
        let Some(gt) = after.find('>') else {
            paths_done.push_str(after);
            cur = "";
            break;
        };
        let is_self_closing = after[..gt].ends_with('/');
        let raw_tag = if is_self_closing {
            &after[..gt - 1]
        } else {
            &after[..gt]
        };

        let style = attr_str(raw_tag, "style").unwrap_or("");
        let class_attr = attr_str(raw_tag, "class").unwrap_or("");
        let stroke_val = attr_str(raw_tag, "stroke")
            .or_else(|| style_val(style, "stroke"))
            .unwrap_or("");
        let has_stroke = (!stroke_val.is_empty() && stroke_val != "none")
            || class_attr
                .split_whitespace()
                .any(|c| c.starts_with("stroke-"));
        let has_fill = style_val(style, "fill")
            .or_else(|| attr_str(raw_tag, "fill"))
            .is_some_and(|value| !value.is_empty() && value != "none")
            || class_attr
                .split_whitespace()
                .any(|c| c.starts_with("fill-"));
        let d_val = attr_str(raw_tag, "d").unwrap_or("").trim();

        let pts = parse_path_points(d_val);
        let is_zero_area = pts.len() < 2
            || pts.windows(2).all(|w| (w[0].x - w[1].x).abs() < 0.01)
            || pts.windows(2).all(|w| (w[0].y - w[1].y).abs() < 0.01);

        // 1. 刪除空路徑，或「零面積線段且沒有 stroke」的幽靈路徑
        if d_val.is_empty() || (!has_stroke && (!has_fill || is_zero_area)) {
            if !is_self_closing {
                if let Some(close_end) = after[gt + 1..].find("</path>") {
                    cur = &after[gt + 1 + close_end + "</path>".len()..];
                    continue;
                }
            }
            cur = &after[gt + 1..];
            continue;
        }

        let mut tag_fixed = fix_element_colors(raw_tag, "path", &css_fills, &css_strokes);

        // 2. 若是純水平/垂直線段但被填了色，強制改回 fill="none"
        if is_zero_area {
            if let Some(f_pos) = tag_fixed.find(r#" fill=""#) {
                let before = &tag_fixed[..f_pos];
                let after_f = &tag_fixed[f_pos + r#" fill=""#.len()..];
                if let Some(q_end) = after_f.find('"') {
                    tag_fixed = format!(r#"{before} fill="none"{}"#, &after_f[q_end + 1..]);
                }
            }
        }

        if tag_fixed.contains("marker-") {
            append_arrowheads(&mut paths_done, &tag_fixed, &pts);
        }
        if let Some(dasharray) = style_val(style, "stroke-dasharray") {
            let clean_dash = dasharray.replace(',', " ");
            if attr_str(raw_tag, "stroke-dasharray").is_none() {
                tag_fixed.push_str(&format!(r#" stroke-dasharray="{clean_dash}""#));
            }
            // D2 also uses dashed paths for static 3D borders and ordinary edges.
            if let Some(animation) = style_val(style, "animation")
                && animation
                    .split_whitespace()
                    .any(|token| token == "dashdraw")
                && let Some(dur) = animation
                    .split_whitespace()
                    .find(|token| token.ends_with('s'))
                && let Some(offset) =
                    style_val(style, "stroke-dashoffset").and_then(|v| v.parse::<f32>().ok())
            {
                if attr_str(raw_tag, "stroke-dashoffset").is_none() {
                    tag_fixed.push_str(r#" stroke-dashoffset="0""#);
                }
                paths_done.push_str(&format!(
                    r#"{tag_fixed}><animate attributeName="stroke-dashoffset" from="0" to="{offset}" dur="{dur}" repeatCount="indefinite" />"#
                ));
                if is_self_closing {
                    paths_done.push_str("</path>");
                }
                cur = &after[gt + 1..];
                continue;
            }
        }
        paths_done.push_str(&tag_fixed);
        paths_done.push_str(if is_self_closing { "/>" } else { ">" });
        cur = &after[gt + 1..];
    }
    paths_done.push_str(cur);

    // Only D2 shapes and connections with a stroke should draw outlines.
    // Fill-only label backgrounds inherit the SVG default of no stroke.
    // The extracted diagram can inherit xlink:href bindings from the discarded outer SVG.
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" fill="none" stroke="none" stroke-width="2" viewBox="{vb_x} {vb_y} {vb_w} {vb_h}">{paths_done}</svg>"#
    )
}

// Keep arrowheads in the path's coordinate system, including any enclosing
// frame/group translations. The triangle itself needs no transform.
fn append_arrowheads(out: &mut String, tag: &str, pts: &[Vec2]) {
    use std::fmt::Write;
    if pts.len() < 2 {
        return;
    }
    let stroke = attr_str(tag, "stroke").unwrap_or("#0A0F25");
    let transform = attr_str(tag, "transform")
        .map(|value| format!(r#" transform="{value}""#))
        .unwrap_or_default();
    let last = pts.len() - 1;
    for (marker, end, previous) in [
        ("marker-start", pts[0], pts[1]),
        ("marker-end", pts[last], pts[last - 1]),
    ] {
        if !attr_str(tag, marker).is_some_and(|v| v.starts_with("url(")) {
            continue;
        }
        let Some(direction) = (end - previous).try_normalize() else {
            continue;
        };
        let tip = end + direction * 3.;
        let base = end - direction * 9.;
        let side = direction.perp() * 5.;
        let [a, b] = [base - side, base + side];
        write!(out, r#"<polygon points="{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}" fill="{stroke}" stroke="none"{transform}/>"#,
            tip.x, tip.y, a.x, a.y, b.x, b.y).unwrap();
    }
}

fn parse_path_points(d: &str) -> Vec<Vec2> {
    use vut_core::VectorPathEl::*;
    // Use the renderer's own SVG parser so relative commands, compact
    // numbers and curve control points resolve exactly as the line does.
    let Ok(path) = vut_core::VectorPath::from_svg_d(d) else {
        return Vec::new();
    };
    let mut points = Vec::new();
    for command in path.0 {
        match command {
            MoveTo(p) | LineTo(p) => points.push(Vec2::from_array(p)),
            QuadTo(c, p) => points.extend([c, p].map(Vec2::from_array)),
            CurveTo(c1, c2, p) => points.extend([c1, c2, p].map(Vec2::from_array)),
            ClosePath => {}
        }
    }
    points.dedup();
    points
}

#[test]
fn table_and_class_text_preserve_colors_and_alignment() {
    let doc = roxmltree::Document::parse(
        r##"<svg><text x="100" y="30" fill="#FFFFFF" style="text-anchor:middle;font-size:24px">MyClass</text>
        <text x="30" y="60" style="text-anchor:start">field</text>
        <text x="200" y="60" style="text-anchor:end">List&lt;int&gt;</text></svg>"##,
    ).unwrap();
    let texts = extract_svg_texts(&doc);
    assert_eq!(texts.len(), 3);
    assert_eq!(texts[0].color, Color::srgb_u8(255, 255, 255));
    assert_eq!(texts[0].anchor_offset, -50.);
    assert_eq!(texts[1].anchor_offset, 0.);
    assert_eq!(texts[2].anchor_offset, -100.);
    assert_eq!(texts[2].content, "List<int>");
}

#[test]
fn markdown_viewport_and_multiline_labels_keep_their_coordinates() {
    let doc = roxmltree::Document::parse(
        r#"<svg viewBox="0 0 400 300">
        <svg class="d2-123 d2-svg" viewBox="-20 -10 400 300">
          <svg x="80" y="-10"><text x="3" y="32">Title</text></svg>
          <text x="40" y="60"><tspan x="40" dy="0">A</tspan><tspan x="40" dy="18">B</tspan></text>
        </svg></svg>"#,
    )
    .unwrap();
    let diagram = diagram_svg(&doc);
    assert_eq!(inner_viewbox(diagram), (-20., -10., 400., 300.));
    let vector = d2_dash_svg_to_smil(diagram);
    assert!(roxmltree::Document::parse(&vector).is_ok());
    assert!(vector.contains(">B</tspan>"));
    let texts = extract_svg_texts(&doc);
    assert_eq!(texts.len(), 3);
    assert_eq!(
        (texts[0].x, texts[0].y, texts[0].anchor_offset),
        (83., 22., 0.)
    );
    assert_eq!((texts[1].y, texts[2].y), (60., 78.));
    assert_eq!(texts[2].content, "B");
}

#[test]
fn only_explicit_d2_dashdraw_paths_animate() {
    let vector = d2_dash_svg_to_smil(
        r##"<svg viewBox="0 0 300 300">
        <path d="M0,0 L15,-15 L54,-15 L54,29 L39,44 L0,44 L0,0 L39,0 L39,44 M39,0 L54,-15" stroke="#0D32B2" fill="none" class=" stroke-B2" style="stroke-width:1.5;stroke-dasharray:7.5,7.450394;"/>
        <path d="M 19 189 L 19 285" stroke="#0D32B2" class="connection stroke-B2" style="stroke-width:1.5;stroke-dasharray:6,5.960315;"></path>
        <path d="M 19 45 L 19 141" stroke="#0D32B2" class="connection animated-connection stroke-B1" style="stroke-width:1.5;stroke-dasharray:7.5,7.450394;stroke-dashoffset:-149.50394;animation: dashdraw 3.725197s linear infinite;"/>
    </svg>"##,
    );
    let doc = roxmltree::Document::parse(&vector).unwrap();
    let paths: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("path"))
        .collect();
    assert_eq!(paths.len(), 3);
    assert_eq!(paths[0].attribute("stroke-dasharray"), Some("7.5 7.450394"));
    assert_eq!(paths[1].attribute("stroke-dasharray"), Some("6 5.960315"));
    let animations: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("animate"))
        .collect();
    assert_eq!(animations.len(), 1);
    assert_eq!(animations[0].parent(), Some(paths[2]));
    assert_eq!(animations[0].attribute("dur"), Some("3.725197s"));
    assert_eq!(animations[0].attribute("to"), Some("-149.50394"));
}

#[test]
fn preview_keeps_explicit_shape_fills_and_theme_fallbacks() {
    let svg = r##"<svg viewBox="0 0 200 100">
    <style>.fill-B4 {fill:#abcdef;}</style>
    <rect width="10" height="10" fill="#000000"/>
    <path d="M0,10 L10,0 L20,10 L10,20 Z" fill="#3488F9" stroke="#000"/>
    <path d="M0,10 L10,0 L20,10 Z" style="fill:#F34B55"/>
    <path d="M0,10 L10,0 L20,10 Z" class="fill-B4"/>
    <path d="M0,10 L10,0 L20,10 Z" stroke="#000" fill="none"/>
    </svg>"##;
    let vector = d2_dash_svg_to_smil(svg);
    let doc = roxmltree::Document::parse(&vector).unwrap();
    let fills: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("path") || n.has_tag_name("rect"))
        .map(|n| n.attribute("fill").unwrap())
        .collect();
    assert_eq!(fills, ["#000000", "#3488F9", "#F34B55", "#abcdef", "none"]);
}

#[test]
fn dashed_sketch_overlay_does_not_cover_gaps() {
    let vector = d2_dash_svg_to_smil(
        r##"<svg viewBox="0 0 80 40">
      <style>.stroke-B1 {stroke:#000000;}</style>
      <g class="shape">
        <path d="M10,10 L70,10 L70,30 L10,30 Z" fill="#ff0000" stroke="#0000ff" style="stroke-width:2;stroke-dasharray:8,8"/>
        <rect class="sketch-overlay-bright" x="10" y="10" width="60" height="20" fill="url(#paper)"/>
      </g>
      <rect x="10" y="34" width="60" height="4" fill="none" stroke="#000000"/>
    </svg>"##,
    );
    let scene = vut::AnimatedVector::from_svg_str(&vector).unwrap();
    let pixels = vut::vector::raster::rasterize_vector_document(
        &scene.document,
        80,
        40,
        [0, 0, 0, 255],
        Default::default(),
    )
    .unwrap();
    let pixel = |x: usize, y: usize| &pixels.data()[4 * (80 * y + x)..4 * (80 * y + x + 1)];
    assert_eq!(pixel(14, 9), [0, 0, 255, 255]);
    assert_eq!(pixel(22, 9), [0, 0, 0, 0]);
    assert_eq!(pixel(22, 10), [255, 0, 0, 255]);
    assert_eq!(pixel(22, 33), [0, 0, 0, 255]);
}

#[test]
fn arrow_label_background_has_no_inherited_outline() {
    let vector = d2_dash_svg_to_smil(
        r##"<svg viewBox="0 0 80 60">
        <style>.stroke-B1 {stroke:#0000ff;}</style>
        <rect x="0" y="0" width="80" height="60" fill="#ffffff" stroke-width="0"/>
        <g>
          <path class="connection stroke-B1" d="M40 0 L40 60" fill="none"/>
          <rect x="19" y="16" width="42" height="27" rx="10" fill="#ffff00"/>
          <text x="40" y="35" class="text-italic" style="text-anchor:middle;font-size:16px">Hello</text>
        </g>
        <rect x="3" y="3" width="10" height="10" stroke="#ff0000" fill="none"/>
        </svg>"##,
    );
    let scene = vut::AnimatedVector::from_svg_str(&vector).unwrap();
    let pixels = vut::vector::raster::rasterize_vector_document(
        &scene.document,
        80,
        60,
        [0, 0, 0, 255],
        Default::default(),
    )
    .unwrap();
    let pixel = |x: usize, y: usize| &pixels.data()[4 * (80 * y + x)..4 * (80 * y + x + 1)];
    assert_eq!(pixel(18, 29), [255, 255, 255, 255]);
    assert_eq!(pixel(19, 29), [255, 255, 0, 255]);
    assert_eq!(pixel(40, 8), [0, 0, 255, 255]);
    assert_eq!(pixel(3, 8), [255, 0, 0, 255]);
}

#[test]
fn preview_preserves_xlink_inherited_from_outer_svg() {
    let doc = roxmltree::Document::parse(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink">
          <svg class="d2-svg" viewBox="0 0 100 100">
            <defs><rect id="board" width="40" height="20"/></defs>
            <g style="animation: d2Transition-0 2s infinite"><use xlink:href="#board"/></g>
          </svg>
        </svg>"##,
    )
    .unwrap();
    let vector = d2_dash_svg_to_smil(diagram_svg(&doc));
    vut::AnimatedVector::from_svg_str(&vector).unwrap();
    let preview = roxmltree::Document::parse(&vector).unwrap();
    let node = preview
        .descendants()
        .find(|n| n.has_tag_name("use"))
        .unwrap();
    assert_eq!(
        node.attribute(("http://www.w3.org/1999/xlink", "href")),
        Some("#board")
    );
}

#[test]
fn tala_preview_draws_only_the_arrow_at_the_edge_endpoint() {
    let svg = r##"<svg viewBox="-101 -101 439 268">
        <g style="animation: d2Transition-1 3600ms infinite">
          <marker id="mk" markerWidth="10" markerHeight="12" refX="7" refY="6" viewBox="0 0 10 12">
            <polygon points="0,0 10,6 0,12" fill="#170034"/>
          </marker>
          <path d="M 89 33 L 170 33" stroke="#170034" fill="none" marker-end="url(#mk)"/>
        </g>
    </svg>"##;
    let preview = d2_dash_svg_to_smil(svg);
    vut::AnimatedVector::from_svg_str(&preview).unwrap();
    let doc = roxmltree::Document::parse(&preview).unwrap();
    let mut arrows = doc
        .descendants()
        .filter(|node| node.has_tag_name("polygon"));
    let arrow = arrows.next().unwrap();
    assert_eq!(
        arrow.attribute("points"),
        Some("173.00,33.00 161.00,28.00 161.00,38.00")
    );
    assert_eq!(arrow.attribute("fill"), Some("#170034"));
    assert!(arrows.next().is_none());
}

#[test]
fn arrow_position_matches_rendered_path_inside_translated_frame() {
    for d in ["M89 33h81", "M89,33l81,0", "M89 33c20 0 81 0 81 0"] {
        let svg = format!(
            r##"<svg viewBox="-101 -101 439 268"><g transform="translate(9 12)"><path id="edge" marker-end="url(#mk)" d="{d}" stroke="#170034"/></g></svg>"##
        );
        let preview = d2_dash_svg_to_smil(&svg);
        let vector = vut::AnimatedVector::from_svg_str(&preview).unwrap();
        let vut_core::VectorNode::Group(group) = &vector.document.nodes[0] else {
            panic!("missing group")
        };
        let vut_core::VectorNode::Shape(arrow) = &group.children[0] else {
            panic!("missing arrowhead")
        };
        assert_eq!(
            arrow.path.0[0],
            vut_core::VectorPathEl::MoveTo([173., 33.]),
            "{d}"
        );
        assert_eq!(group.children.len(), 2);
    }
}
