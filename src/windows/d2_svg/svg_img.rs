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

struct FetchedIconPayload {
    target_entity: Entity,
    width: f32,
    height: f32,
    url: String,
    bytes: Vec<u8>,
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
                bytes: bytes.clone(),
            });
            continue;
        }

        #[cfg(target_arch = "wasm32")]
        let fetch_url = raw_url.replace("https://icons.d2lang.com/", "/d2-icons/");

        #[cfg(not(target_arch = "wasm32"))]
        let fetch_url = raw_url.clone();

        let cache = Arc::clone(&channel.cache);
        let req = ehttp::Request::get(&fetch_url);

        ehttp::fetch(req, move |res| {
            if let Ok(resp) = res {
                if resp.ok && !resp.bytes.is_empty() {
                    if let Ok(mut map) = cache.lock() {
                        map.insert(raw_url.clone(), resp.bytes.clone());
                    }
                    let _ = tx.send(FetchedIconPayload {
                        target_entity: slot_entity,
                        width,
                        height,
                        url: raw_url,
                        bytes: resp.bytes,
                    });
                } else {
                    warn!("D2 Icon HTTP status ({}): {}", resp.status, fetch_url);
                }
            } else if let Err(err) = res {
                warn!("D2 Icon fetch failed ({}): {}", fetch_url, err);
            }
        });
    }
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

        let is_svg =
            payload.url.to_lowercase().ends_with(".svg") || bytes_contain_svg_tag(&payload.bytes);

        if is_svg {
            if let Ok(raw_svg) = String::from_utf8(payload.bytes) {
                if let Ok(vec_icon) = AnimatedVector::from_svg_str(&raw_svg) {
                    commands
                        .entity(payload.target_entity)
                        .with_children(|slot| {
                            let icon_ent = AnimatedVectorView::new(vec_icon)
                                .width(payload.width)
                                .height(payload.height)
                                .spawn(slot, &env);

                            slot.commands().entity(icon_ent).insert((
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                Pickable::IGNORE,
                            ));
                        });
                }
            }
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
                &payload.bytes,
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
            }
        }
    }
}

fn extract_attr<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(r#"{name}=""#);
    let start = attrs.find(&key)? + key.len();
    let end = attrs[start..].find('"')? + start;
    Some(&attrs[start..end])
}
