use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use bevy::prelude::*;
use vut::{AnimatedVector, AnimatedVectorView, HasModifier, VutEnvironment, Widget};

#[derive(Component)]
pub struct D2SvgIconSlot {
    pub orig_x: f32,
    pub orig_y: f32,
    pub orig_w: f32,
    pub orig_h: f32,
}

const BROKEN_ICON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M3 2 H16 L21 7 V22 H3 Z" fill="#CBE0FB" stroke="#8C8C8C" stroke-width="1.6" stroke-linejoin="miter"/><path d="M16 2 V7 H21 Z" fill="#FFFFFF" stroke="#8C8C8C" stroke-width="1.6" stroke-linejoin="miter"/><path d="M6.2 10.6 H12.2 C13.1 10.6 13.7 9.9 13.7 9.1 C13.7 8.4 13.1 7.8 12.4 7.7 C12.1 6.5 11.1 5.7 9.9 5.7 C8.6 5.7 7.6 6.6 7.4 7.8 C6.5 7.9 5.8 8.6 5.8 9.5 C5.8 10.1 6.0 10.6 6.2 10.6 Z" fill="#FFFFFF"/><path d="M4 21.2 C6.2 15.6 9.6 13.8 12.6 15.2 C15.2 16.4 17.4 18.2 20 21.2 Z" fill="#58A528"/><path d="M10.5 23 L23 10.5 L23 14.2 L14.2 23 Z" fill="#FFFFFF"/></svg>"##;

struct FetchedIconPayload {
    target_entity: Entity,
    width: f32,
    height: f32,
    url: String,
    bytes: Option<Vec<u8>>,
}

#[derive(Resource)]
pub struct IconFetchChannel {
    tx: Sender<FetchedIconPayload>,
    rx: Mutex<Receiver<FetchedIconPayload>>,
    cache: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

impl Default for IconFetchChannel {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self {
            tx,
            rx: Mutex::new(rx),
            cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

#[derive(Clone)]
pub struct SvgImageItem {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub href: String,
}

pub fn extract_svg_images(svg: &str) -> Vec<SvgImageItem> {
    let mut items = Vec::new();
    let tag_prefix = "\u{003C}image ";

    for seg in svg.split(tag_prefix) {
        let Some(end_idx) = seg.find('>') else {
            continue;
        };
        let attrs = &seg[..end_idx];

        let Some(href) = extract_attr(attrs, "href").or_else(|| extract_attr(attrs, "xlink:href"))
        else {
            continue;
        };

        let x = extract_attr(attrs, "x")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(0.0);
        let y = extract_attr(attrs, "y")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(0.0);
        let w = extract_attr(attrs, "width")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(32.0);
        let h = extract_attr(attrs, "height")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(32.0);

        items.push(SvgImageItem {
            x,
            y,
            w,
            h,
            href: href.to_string(),
        });
    }
    items
}

pub fn spawn_svg_icon_slots(
    stage: &mut ChildSpawnerCommands,
    channel: &IconFetchChannel,
    images: Vec<SvgImageItem>,
    vb_x: f32,
    vb_y: f32,
    offset_x: f32,
    offset_y: f32,
    scale: f32,
) {
    for img in images {
        let left = offset_x + (img.x - vb_x) * scale;
        let top = offset_y + (img.y - vb_y) * scale;
        let width = img.w * scale;
        let height = img.h * scale;

        let slot_entity = stage
            .spawn((
                D2SvgIconSlot {
                    orig_x: img.x,
                    orig_y: img.y,
                    orig_w: img.w,
                    orig_h: img.h,
                },
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(left),
                    top: Val::Px(top),
                    width: Val::Px(width),
                    height: Val::Px(height),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .id();

        let tx = channel.tx.clone();
        let raw_url = img
            .href
            .trim()
            .trim_end_matches("%22")
            .trim_matches('"')
            .to_string();

        if let Ok(cache) = channel.cache.lock()
            && let Some(bytes) = cache.get(&raw_url)
        {
            let _ = tx.send(FetchedIconPayload {
                target_entity: slot_entity,
                width,
                height,
                url: raw_url,
                bytes: Some(bytes.clone()),
            });
            continue;
        }

        #[cfg(target_arch = "wasm32")]
        let fetch_url = wasm_proxy_url(&raw_url);

        #[cfg(not(target_arch = "wasm32"))]
        let fetch_url = raw_url.clone();

        let fallback_url = (fetch_url != raw_url).then(|| raw_url.clone());
        fetch_icon_bytes(
            fetch_url,
            fallback_url,
            raw_url,
            slot_entity,
            width,
            height,
            Arc::clone(&channel.cache),
            tx,
        );
    }
}

fn is_valid_icon_response(resp: &ehttp::Response) -> bool {
    resp.ok
        && !resp.bytes.is_empty()
        && !resp
            .content_type()
            .is_some_and(|ct| ct.to_ascii_lowercase().starts_with("text/html"))
}

#[allow(clippy::too_many_arguments)]
fn fetch_icon_bytes(
    fetch_url: String,
    fallback_url: Option<String>,
    raw_url: String,
    target_entity: Entity,
    width: f32,
    height: f32,
    cache: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    tx: Sender<FetchedIconPayload>,
) {
    let req = ehttp::Request::get(&fetch_url);
    ehttp::fetch(req, move |res| {
        if let Ok(resp) = res {
            if is_valid_icon_response(&resp) {
                if let Ok(mut map) = cache.lock() {
                    map.insert(raw_url.clone(), resp.bytes.clone());
                }
                let _ = tx.send(FetchedIconPayload {
                    target_entity,
                    width,
                    height,
                    url: raw_url,
                    bytes: Some(resp.bytes),
                });
                return;
            }
            warn!("D2 Icon HTTP status ({}): {}", resp.status, fetch_url);
        } else if let Err(err) = res {
            warn!("D2 Icon fetch failed ({}): {}", fetch_url, err);
        }

        if let Some(direct_url) = fallback_url {
            fetch_icon_bytes(
                direct_url,
                None,
                raw_url,
                target_entity,
                width,
                height,
                cache,
                tx,
            );
        } else {
            let _ = tx.send(FetchedIconPayload {
                target_entity,
                width,
                height,
                url: raw_url,
                bytes: None,
            });
        }
    });
}

fn bytes_contain_svg_tag(bytes: &[u8]) -> bool {
    let limit = bytes.len().min(256);
    let slice = &bytes[..limit];
    for w in slice.windows(4) {
        if w[0] == 60
            && w[1].eq_ignore_ascii_case(&b's')
            && w[2].eq_ignore_ascii_case(&b'v')
            && w[3].eq_ignore_ascii_case(&b'g')
        {
            return true;
        }
    }
    false
}

fn spawn_svg_icon(
    commands: &mut Commands,
    target_entity: Entity,
    width: f32,
    height: f32,
    env: &VutEnvironment,
    svg: &str,
) -> bool {
    let Ok(vec_icon) = AnimatedVector::from_svg_str(svg) else {
        return false;
    };
    commands.entity(target_entity).with_children(|slot| {
        let icon_ent = AnimatedVectorView::new(vec_icon)
            .width(width)
            .height(height)
            .spawn(slot, env);

        slot.commands().entity(icon_ent).insert((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            Pickable::IGNORE,
        ));
    });
    true
}

pub(super) fn poll_fetched_d2_icons(
    channel: Res<IconFetchChannel>,
    mut commands: Commands,
    slot_q: Query<Entity, With<D2SvgIconSlot>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Ok(rx) = channel.rx.lock() else {
        return;
    };

    let env = VutEnvironment::default();

    while let Ok(payload) = rx.try_recv() {
        if slot_q.get(payload.target_entity).is_err() {
            continue;
        }

        let Some(bytes) = payload.bytes else {
            spawn_svg_icon(
                &mut commands,
                payload.target_entity,
                payload.width,
                payload.height,
                &env,
                BROKEN_ICON_SVG,
            );
            continue;
        };

        let is_svg =
            payload.url.to_lowercase().ends_with(".svg") || bytes_contain_svg_tag(&bytes);

        let rendered = if is_svg {
            String::from_utf8(bytes).ok().is_some_and(|raw_svg| {
                spawn_svg_icon(
                    &mut commands,
                    payload.target_entity,
                    payload.width,
                    payload.height,
                    &env,
                    &raw_svg,
                )
            })
        } else {
            let lower = payload.url.to_lowercase();
            let format = if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
                bevy::image::ImageFormat::Jpeg
            } else if lower.ends_with(".webp") {
                bevy::image::ImageFormat::WebP
            } else {
                bevy::image::ImageFormat::Png
            };

            if let Ok(bevy_img) = Image::from_buffer(
                &bytes,
                bevy::image::ImageType::Format(format),
                bevy::image::CompressedImageFormats::NONE,
                true,
                bevy::image::ImageSampler::default(),
                bevy::asset::RenderAssetUsages::default(),
            ) {
                let handle = images.add(bevy_img);
                commands
                    .entity(payload.target_entity)
                    .insert(ImageNode::new(handle));
                true
            } else {
                false
            }
        };

        if !rendered {
            spawn_svg_icon(
                &mut commands,
                payload.target_entity,
                payload.width,
                payload.height,
                &env,
                BROKEN_ICON_SVG,
            );
        }
    }
}

fn extract_attr<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(r#"{name}=""#);
    let start = attrs.find(&key)? + key.len();
    let end = attrs[start..].find('"')? + start;
    Some(&attrs[start..end])
}

#[cfg(any(target_arch = "wasm32", test))]
fn percent_encode_query_value(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{:02X}", byte));
        }
    }
    out
}

#[cfg(any(target_arch = "wasm32", test))]
fn wasm_proxy_url(raw_url: &str) -> String {
    if let Some(rest) = raw_url.strip_prefix("https://icons.d2lang.com/") {
        format!("/d2-icons/{rest}")
    } else if raw_url.starts_with("https://") || raw_url.starts_with("http://") {
        format!("/d2-icons/?url={}", percent_encode_query_value(raw_url))
    } else {
        raw_url.to_string()
    }
}

#[test]
fn broken_icon_svg_parses() {
    assert!(AnimatedVector::from_svg_str(BROKEN_ICON_SVG).is_ok());
}

#[test]
fn wasm_proxy_url_routes_external_and_keeps_data_urls() {
    assert_eq!(
        wasm_proxy_url("https://icons.d2lang.com/icons/aws/compute/ec2.svg"),
        "/d2-icons/icons/aws/compute/ec2.svg"
    );
    assert_eq!(
        wasm_proxy_url("https://go.dev/images/go-logo-blue.svg"),
        "/d2-icons/?url=https%3A%2F%2Fgo.dev%2Fimages%2Fgo-logo-blue.svg"
    );
    assert_eq!(
        wasm_proxy_url("data:image/png;base64,abc"),
        "data:image/png;base64,abc"
    );
}
