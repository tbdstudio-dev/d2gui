use super::UiRootEntity;
use crate::{
    canvas::{
        CanvasArrow, CanvasShape, CanvasToolMode, CanvasVars, D2Var,
        action::{CanvasAction, variable_source},
        arrow::ArrowLabelVisual,
        shape::ShapeKind,
        vars::{HAND_LIMIT, VariableEdit},
    },
    ime_input::{ImeInputBox, spawn_ime_input},
    windows::{BlockingModal, d2_source_code::D2SourceState},
};
use bevy::{
    picking::{events::PointerClick, hover::Hovered},
    prelude::*,
    text::FontSize,
};

pub(super) struct HandPlugin;
impl Plugin for HandPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hand>()
            .add_observer(on_editor_keyboard)
            .add_systems(
                Update,
                (rebuild, position_cards, card_actions, editor).chain(),
            )
            .add_systems(PostUpdate, links.after(bevy::ui::UiSystems::PostLayout));
    }
}

const WIDTH: f32 = 120.;
const PANEL: Color = Color::srgb(0.105, 0.11, 0.18);
const LILAC: Color = Color::srgb(0.74, 0.65, 1.);
#[derive(Resource, Default)]
struct Hand {
    pinned: std::collections::HashSet<String>,
    open: Option<Option<D2Var>>,
    action: Option<Action>,
}
#[derive(Component)]
pub(crate) struct HandControl;
#[derive(Component)]
struct Card(usize, String);
#[derive(Component)]
struct CardAction;
#[derive(Component)]
struct Editor {
    key: Entity,
    value: Entity,
    error: Entity,
    old: Option<String>,
}
#[derive(Clone, Copy)]
enum Action {
    Save,
    Delete,
    Cancel,
}

fn caption(p: &mut ChildSpawnerCommands, s: &str, size: f32, color: Color) -> Entity {
    p.spawn((
        Text::new(s),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        TextLayout::no_wrap(),
        Pickable::IGNORE,
    ))
    .id()
}

fn button(p: &mut ChildSpawnerCommands, s: &str) -> Entity {
    p.spawn((
        Node {
            padding: UiRect::axes(px(9), px(5)),
            border_radius: BorderRadius::all(px(6)),
            ..default()
        },
        BackgroundColor(Color::srgb(0.25, 0.22, 0.41)),
        Pickable::default(),
    ))
    .with_children(|b| {
        caption(b, s, 13., Color::WHITE);
    })
    .id()
}

fn rebuild(
    mut commands: Commands,
    root: Res<UiRootEntity>,
    vars: Query<&CanvasVars>,
    controls: Query<Entity, With<HandControl>>,
    mut hand: ResMut<Hand>,
    mut last: Local<Option<Vec<D2Var>>>,
) {
    let items = vars.single().map(|v| v.vars.as_slice()).unwrap_or_default();
    if last.as_deref() == Some(items) {
        return;
    }
    *last = Some(items.to_vec());
    hand.pinned
        .retain(|key| items.iter().any(|v| v.key == *key));
    for e in &controls {
        commands.entity(e).despawn();
    }
    commands.entity(root.0).with_children(|p| {
        let full = items.len() >= HAND_LIMIT;
        let add = p
            .spawn((
                HandControl,
                Node {
                    position_type: PositionType::Absolute,
                    right: px(14),
                    bottom: px(14),
                    padding: UiRect::all(px(10)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(PANEL),
                Pickable::default(),
            ))
            .with_children(|b| {
                caption(
                    b,
                    if full {
                        "24/24"
                    } else if items.is_empty() {
                        "+ Variables"
                    } else {
                        "+"
                    },
                    16.,
                    LILAC,
                );
            })
            .id();
        if !full {
            p.commands()
                .entity(add)
                .observe(|_: On<PointerClick>, mut h: ResMut<Hand>| h.open = Some(None));
        }
        for (i, item) in items.iter().enumerate() {
            let key = item.key.clone();
            let click = |links: bool| {
                let v = item.clone();
                move |mut ev: On<PointerClick>,
                      mode: Res<CanvasToolMode>,
                      modal: crate::windows::ActiveModalGuard,
                      mut h: ResMut<Hand>,
                      mut commands: Commands| {
                    ev.propagate(false);
                    if ev.button != PointerButton::Primary || modal.is_any_open() {
                        return;
                    }
                    if *mode == CanvasToolMode::Delete {
                        commands.queue(CanvasAction::Variable(VariableEdit::Remove(v.key.clone())));
                    } else if links {
                        if !h.pinned.remove(&v.key) {
                            h.pinned.insert(v.key.clone());
                        }
                    } else {
                        h.open = Some(Some(v.clone()));
                    }
                }
            };
            p.spawn((
                HandControl,
                Card(i, key),
                Hovered::default(),
                ZIndex(i as i32),
                Node {
                    position_type: PositionType::Absolute,
                    width: px(WIDTH),
                    height: px(124),
                    bottom: px(-32),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(11)),
                    padding: UiRect::all(px(9)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(PANEL),
                BorderColor::all(LILAC),
                Pickable::default(),
            ))
            .observe(click(false))
            .with_children(|b| {
                caption(b, &item.key, 15., LILAC);
                caption(b, &item.value, 13., Color::WHITE);
                let pin = button(b, "Links");
                b.commands()
                    .entity(pin)
                    .insert(CardAction)
                    .observe(click(true));
            });
        }
    });
}

fn card_actions(
    mode: Res<CanvasToolMode>,
    source: Res<D2SourceState>,
    vars: Query<Ref<CanvasVars>>,
    cards: Query<&Card>,
    mut buttons: Query<(&ChildOf, &Children, &mut BackgroundColor), With<CardAction>>,
    mut labels: Query<&mut Text>,
) {
    if !mode.is_changed() && !source.is_changed() && !vars.iter().any(|v| v.is_changed()) {
        return;
    }
    let deleting = *mode == CanvasToolMode::Delete;
    let custom = deleting
        && vars
            .single()
            .is_ok_and(|v| !source.code.contains(&v.to_string()));
    for (parent, children, mut bg) in &mut buttons {
        let Ok(Card(_, key)) = cards.get(parent.parent()) else {
            continue;
        };
        let (label, color) = if !deleting {
            ("Links", Color::srgb(0.25, 0.22, 0.41))
        } else if source.code.contains(&format!("${{{key}}}")) {
            ("In use", Color::srgb(0.28, 0.28, 0.32))
        } else if custom {
            ("Edit source", Color::srgb(0.28, 0.28, 0.32))
        } else {
            ("Delete", Color::srgb(0.65, 0.10, 0.16))
        };
        if bg.0 != color {
            bg.0 = color;
        }
        if let Ok(mut text) = labels.get_mut(children[0])
            && text.0 != label
        {
            text.0 = label.into();
        }
    }
}

fn placement(width: f32, n: usize, i: usize) -> (f32, f32) {
    let offset = i as f32 - (n as f32 - 1.) / 2.;
    let step = ((width - 140. - WIDTH) / n.saturating_sub(1).max(1) as f32).clamp(0., WIDTH + 12.);
    (
        (width - WIDTH) / 2. + offset * step,
        (offset * 2.).clamp(-8., 8.),
    )
}

fn position_cards(
    window: Single<&Window>,
    time: Res<Time>,
    hand: Res<Hand>,
    mut cards: Query<(
        &Card,
        &Hovered,
        &mut Node,
        &mut UiTransform,
        &mut ZIndex,
        &mut BackgroundColor,
    )>,
) {
    let n = cards.iter().len();
    for (Card(i, key), over, mut node, mut tf, mut z, mut bg) in &mut cards {
        let (x, angle) = placement(window.width(), n, *i);
        if node.left != px(x) {
            node.left = px(x);
        }
        z.set_if_neq(ZIndex(if over.get() { 100 } else { *i as i32 }));
        let target = if over.get() { 0. } else { -32. - angle.abs() };
        let Val::Px(y) = node.bottom else { continue };
        if y != target {
            node.bottom = px(if (target - y).abs() < 0.1 {
                target
            } else {
                y + (target - y) * (time.delta_secs() * 18.).min(1.)
            });
        }
        let rotation = Rot2::degrees(if over.get() { 0. } else { angle });
        if tf.rotation != rotation {
            tf.rotation = rotation;
        }
        let color = if hand.pinned.contains(key) {
            Color::srgb(0.27, 0.19, 0.46)
        } else {
            PANEL
        };
        if bg.0 != color {
            bg.0 = color;
        }
    }
}

fn on_editor_keyboard(
    ev: On<crate::keyboard::Keyboard>,
    editors: Query<(), With<Editor>>,
    mut hand: ResMut<Hand>,
) {
    if editors.is_empty() {
        return;
    }
    match *ev.event() {
        crate::keyboard::Keyboard::Cancel => hand.action = Some(Action::Cancel),
        crate::keyboard::Keyboard::Confirm => hand.action = Some(Action::Save),
        _ => {}
    }
}

fn editor(
    mut commands: Commands,
    root: Res<UiRootEntity>,
    mut hand: ResMut<Hand>,
    vars: Query<&CanvasVars>,
    source: Res<D2SourceState>,
    editors: Query<(Entity, &Editor)>,
    modal: crate::windows::ActiveModalGuard,
    inputs: Query<&ImeInputBox>,
    mut texts: Query<&mut Text>,
) {
    if let Some(item) = hand.open.take()
        && !modal.is_any_open()
    {
        commands.entity(root.0).with_children(|p| {
            let mut overlay = p.spawn((
                BlockingModal,
                GlobalZIndex(1000),
                Pickable::default(),
                BackgroundColor(Color::srgba(0., 0., 0., 0.45)),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    top: px(0),
                    width: percent(100),
                    height: percent(100),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
            ));
            let mut fields = None;
            overlay.with_children(|o| {
                o.spawn((
                    BackgroundColor(PANEL),
                    Node {
                        width: px(320),
                        padding: UiRect::all(px(18)),
                        row_gap: px(9),
                        border_radius: BorderRadius::all(px(14)),
                        flex_direction: FlexDirection::Column,
                        ..default()
                    },
                ))
                .with_children(|b| {
                    let old = item.as_ref().map(|v| v.key.clone());
                    let used = old
                        .as_ref()
                        .is_some_and(|k| source.code.contains(&format!("${{{k}}}")));
                    caption(
                        b,
                        if used {
                            "Name (in use)"
                        } else {
                            "Variable name"
                        },
                        16.,
                        LILAC,
                    );
                    let key = spawn_ime_input(b, old.clone().unwrap_or_default());
                    caption(b, "Value · D2 syntax", 14., Color::WHITE);
                    let value = spawn_ime_input(b, item.map(|v| v.value).unwrap_or_default());
                    let error = caption(
                        b,
                        if used {
                            "Remove references to rename or delete"
                        } else {
                            ""
                        },
                        12.,
                        LILAC,
                    );
                    fields = Some(Editor {
                        key,
                        value,
                        error,
                        old: old.clone(),
                    });
                    b.spawn(Node {
                        column_gap: px(8),
                        ..default()
                    })
                    .with_children(|row| {
                        for (label, a) in [
                            ("Save", Action::Save),
                            ("Cancel", Action::Cancel),
                            ("Delete", Action::Delete),
                        ] {
                            if matches!(a, Action::Delete) && (old.is_none() || used) {
                                continue;
                            }
                            let e = button(row, label);
                            row.commands().entity(e).observe(
                                move |_: On<PointerClick>, mut h: ResMut<Hand>| h.action = Some(a),
                            );
                        }
                    });
                });
            });
            overlay.insert(fields.unwrap());
        });
    }
    let Ok((e, fields)) = editors.single() else {
        return;
    };
    let Some(action) = hand.action.take() else {
        return;
    };
    let edit = match action {
        Action::Cancel => {
            commands.entity(e).despawn();
            return;
        }
        Action::Delete => {
            let Some(old) = fields.old.clone() else {
                return;
            };
            VariableEdit::Remove(old)
        }
        Action::Save => {
            let (Ok(key_box), Ok(val_box)) = (inputs.get(fields.key), inputs.get(fields.value))
            else {
                return;
            };
            let v = D2Var::new(key_box.value.trim(), val_box.value.trim());
            match &fields.old {
                Some(k) => VariableEdit::Replace(k.clone(), v),
                None => VariableEdit::Add(v),
            }
        }
    };
    let old = vars.single().cloned().unwrap_or_default();
    if let Err(msg) = edit
        .updated(&old, &source.code)
        .and_then(|next| variable_source(&source.code, &old, &next))
    {
        if let Ok(mut err_text) = texts.get_mut(fields.error) {
            err_text.0 = msg.into();
        }
        return;
    }
    commands.entity(e).despawn();
    commands.queue(CanvasAction::Variable(edit));
}

fn links(
    hand: Res<Hand>,
    cards: Query<(&Card, &Hovered, &UiGlobalTransform, &ComputedNode)>,
    camera: Single<(&Camera, &GlobalTransform)>,
    shapes: Query<(&CanvasShape, &Transform)>,
    arrows: Query<(&CanvasArrow, &ArrowLabelVisual)>,
    positions: Query<&Transform>,
    mut gizmos: Gizmos,
) {
    let (cam, view) = *camera;
    for (Card(_, key), over, tf, node) in &cards {
        if !over.get() && !hand.pinned.contains(key) {
            continue;
        }
        let point = (tf.translation - Vec2::Y * node.size().y * 0.45) * node.inverse_scale_factor();
        let Ok(start) = cam.viewport_to_world_2d(view, point) else {
            continue;
        };
        let token = format!("${{{key}}}");
        let mut draw = |pos: &Transform| {
            let end = pos.translation.truncate();
            let steps = (start.distance(end) / 12.).ceil().clamp(1., 256.) as usize;
            for i in 0..steps {
                gizmos.line_2d(
                    start.lerp(end, i as f32 / steps as f32),
                    start.lerp(end, (i as f32 + 0.6) / steps as f32),
                    LILAC,
                );
            }
            gizmos.circle_2d(end, 5., LILAC);
        };
        for (s, pos) in &shapes {
            if shape_uses_token(s, &token) {
                draw(pos)
            }
        }
        for (a, label) in &arrows {
            if a.label.as_ref().is_some_and(|v| v.contains(&token))
                && let Ok(pos) = positions.get(label.0)
            {
                draw(pos)
            }
        }
    }
}

fn shape_uses_token(shape: &CanvasShape, token: &str) -> bool {
    if shape.label.contains(token) {
        return true;
    }
    match &shape.kind {
        ShapeKind::Basic(b) => b.icon.as_deref().is_some_and(|v| v.contains(token)),
        ShapeKind::Text(_) => false,
        ShapeKind::Class(c) => c.members.iter().any(|m| m.to_string().contains(token)),
        ShapeKind::SqlTable(t) => t
            .columns
            .iter()
            .any(|c| c.name.contains(token) || c.ty.contains(token)),
    }
}

#[test]
fn shape_uses_token_matches_icon_variable() {
    let mut shape = CanvasShape::new(
        "gg".into(),
        "gg".into(),
        ShapeKind::from_d2("image"),
    );
    if let ShapeKind::Basic(b) = &mut shape.kind {
        b.icon = Some("${link}".into());
    }
    assert!(shape_uses_token(&shape, "${link}"));
    assert!(!shape_uses_token(&shape, "${other}"));
}

#[test]
fn hand_fits_and_centers() {
    for n in 1..=24 {
        let (first, _) = placement(960., n, 0);
        let (last, _) = placement(960., n, n - 1);
        assert!(first >= 69. && last + WIDTH <= 891.);
        assert!((first + last + WIDTH - 960.).abs() < 0.01);
    }
}

#[test]
fn editor_saves_and_rebuilds_cards() {
    let mut app = App::new();
    let root = app.world_mut().spawn(Node::default()).id();
    app.insert_resource(UiRootEntity(root))
        .init_resource::<Hand>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<D2SourceState>()
        .init_resource::<crate::canvas::action::History>()
        .add_systems(Update, (editor, rebuild).chain());
    app.world_mut().resource_mut::<Hand>().open = Some(None);
    app.update();
    let w = app.world_mut();
    let fields = w.query::<&Editor>().single(w).unwrap();
    let (key, value) = (fields.key, fields.value);
    w.get_mut::<ImeInputBox>(key).unwrap().value = "server".into();
    w.get_mut::<ImeInputBox>(value).unwrap().value = "API".into();
    w.resource_mut::<Hand>().action = Some(Action::Save);
    app.update();
    let w = app.world_mut();
    assert_eq!(w.query::<&Card>().single(w).unwrap().1, "server");
    assert!(w.query::<&Editor>().iter(w).next().is_none());
    assert_eq!(
        w.resource::<D2SourceState>().code,
        "vars: {\n  server: API\n}"
    );
}

#[test]
fn delete_mode_clicks_respect_references_and_mouse_button() {
    use bevy::picking::{
        backend::HitData,
        events::Pointer,
        pointer::{Location, PointerId},
    };
    let mut app = App::new();
    let root = app.world_mut().spawn(Node::default()).id();
    app.insert_resource(UiRootEntity(root))
        .init_resource::<Hand>()
        .insert_resource(CanvasToolMode::Delete)
        .init_resource::<D2SourceState>()
        .init_resource::<crate::canvas::action::History>()
        .add_systems(Update, (rebuild, card_actions).chain());
    let mut vars = CanvasVars::default();
    vars.set_var("used", "API");
    vars.set_var("free", "DB");
    app.world_mut().resource_mut::<D2SourceState>().code = format!("{vars}\na: \"${{used}}\"");
    app.world_mut().spawn(vars);
    app.update();
    let w = app.world_mut();
    let click = |w: &mut World, key: &str, button, via_button: bool| {
        let (mut entity, _) = w
            .query::<(Entity, &Card)>()
            .iter(w)
            .find(|(_, c)| c.1 == key)
            .unwrap();
        if via_button {
            entity = w
                .query_filtered::<(Entity, &ChildOf), With<CardAction>>()
                .iter(w)
                .find(|(_, p)| p.parent() == entity)
                .unwrap()
                .0;
        }
        let location = Location {
            target: bevy::camera::NormalizedRenderTarget::None {
                width: 1,
                height: 1,
            },
            position: Vec2::ZERO,
        };
        w.trigger(PointerClick {
            entity,
            pointer: Pointer::new(PointerId::Mouse, location),
            button,
            count: 1,
            hit: HitData::new(Entity::PLACEHOLDER, 0., None, None),
            duration: default(),
        });
        w.flush();
    };
    click(w, "used", PointerButton::Primary, false);
    click(w, "free", PointerButton::Secondary, false);
    assert_eq!(w.query::<&CanvasVars>().single(w).unwrap().vars.len(), 2);
    click(w, "free", PointerButton::Primary, true);
    assert_eq!(
        w.query::<&CanvasVars>().single(w).unwrap().vars,
        vec![D2Var::new("used", "API")]
    );
    assert!(w.resource::<Hand>().open.is_none());
    assert!(w.resource::<Hand>().pinned.is_empty());
}
