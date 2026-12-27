use super::{
    UiRootEntity,
    dropdown::{spawn_dropdown, spawn_dropdown_option, spawn_option_with_swatch},
};
use crate::{
    canvas::action::{
        CanvasAction,
        boards::{Boards, Edit, Kind},
    },
    ime_input::{ImeInputBox, spawn_ime_input},
    windows::BlockingModal,
};
use bevy::{
    picking::events::{PointerClick, PointerDrag, PointerPress},
    prelude::*,
};
use vut::{HasModifier, VutEnvironment, Widget, docking::window::SubWindow};

pub struct BoardPlugin;
impl Plugin for BoardPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(toggle)
            .add_observer(open_dialog)
            .add_observer(finish)
            .add_observer(dialog_keys)
            .add_systems(Startup, |mut commands: Commands| commands.trigger(Toggle))
            .add_systems(
                PostUpdate,
                crate::windows::d2_svg::resolve_window_position::<BoardWindow>
                    .after(bevy::ui::UiSystems::Layout),
            )
            .add_systems(Update, (refresh, update_status));
    }
}
#[derive(Component)]
pub struct BoardWindow;
#[derive(Event)]
pub struct Toggle;
#[derive(Component)]
struct Row(Option<Kind>, Vec<String>);
#[derive(Component)]
struct Name;
#[derive(Component)]
struct Dot(usize);
#[derive(Component)]
struct Track;
#[derive(Event, Clone, Copy)]
enum Dialog {
    Add(Kind),
    Rename,
    Duplicate,
    Clear,
    Remove,
}
#[derive(Component)]
struct Popup(Dialog);
#[derive(Component)]
struct Input;
#[derive(Component)]
struct ErrorText;

fn toggle(
    _: On<Toggle>,
    mut cmd: Commands,
    root: Res<UiRootEntity>,
    windows: Query<Entity, With<BoardWindow>>,
) {
    if let Ok(e) = windows.single() {
        cmd.entity(e).despawn();
        return;
    }
    cmd.entity(root.0).with_children(|p| {
        let e = SubWindow::new("Board Types", root.0)
            .frosted(true)
            .state_key("win_boards")
            .absolute()
            .right(px(24))
            .top(px(76))
            .width(px(522))
            .height(px(98))
            .flex_grow(0.)
            .spawn(p, &VutEnvironment::default());
        p.commands()
            .entity(e)
            .insert((BoardWindow, ZIndex(12)))
            .with_children(|w| {
                w.spawn((
                    Row(None, vec![]),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(10),
                        top: px(50),
                        height: px(38),
                        align_items: AlignItems::Center,
                        column_gap: px(5),
                        ..default()
                    },
                ));
            });
    });
}
fn button(
    p: &mut ChildSpawnerCommands,
    label: &str,
    action: impl Fn(&mut Commands, &Boards) + Send + Sync + 'static,
) {
    p.spawn((
        Node {
            height: px(32),
            min_width: px(26),
            padding: UiRect::horizontal(px(6)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border_radius: BorderRadius::all(px(5)),
            ..default()
        },
        BackgroundColor(Color::srgb(0.19, 0.23, 0.3)),
    ))
    .with_children(|p| {
        p.spawn((
            Text::new(label),
            TextFont {
                font_size: FontSize::Px(14.),
                ..default()
            },
            Pickable::IGNORE,
        ));
    })
    .observe(
        move |mut ev: On<PointerClick>, mut cmd: Commands, b: Res<Boards>| {
            ev.propagate(false);
            if ev.button == PointerButton::Primary {
                action(&mut cmd, &b)
            }
        },
    );
}
fn caption(b: &Boards) -> String {
    let name = b.name(b.active);
    let short = if name.chars().count() > 10 {
        format!("{}…", name.chars().take(9).collect::<String>())
    } else {
        name.to_string()
    };
    format!("{}/{} {}", b.active, b.pages.len(), short)
}
#[derive(Component)]
struct Status;
#[derive(Component)]
struct Swatch;

pub(super) fn spawn_status(parent: &mut ChildSpawnerCommands) {
    parent.spawn((
        Swatch,
        Node {
            width: px(12),
            height: px(12),
            border_radius: BorderRadius::all(px(4)),
            ..default()
        },
        BackgroundColor(Boards::color(0)),
    ));
    parent.spawn((
        Status,
        Text::new("Base"),
        TextFont {
            font_size: FontSize::Px(14.),
            ..default()
        },
        TextColor(Color::WHITE),
    ));
}

fn update_status(
    b: Res<Boards>,
    mut labels: Query<&mut Text, With<Status>>,
    mut colors: Query<&mut BackgroundColor, With<Swatch>>,
) {
    if !b.is_changed() {
        return;
    }
    for mut text in &mut labels {
        text.0 = match b.kind {
            Some(kind) if b.active > 0 => format!("{} / {}", kind.label(), b.name(b.active)),
            _ => "Base".into(),
        };
    }
    for mut color in &mut colors {
        color.0 = Boards::color(b.active);
    }
}

fn dot_border(b: &Boards, i: usize) -> BorderColor {
    BorderColor::all(if b.active == i {
        Color::WHITE
    } else {
        Boards::color(i)
    })
}
fn refresh(
    mut cmd: Commands,
    b: Res<Boards>,
    mut rows: Query<(Entity, &mut Row)>,
    mut labels: Query<&mut Text, With<Name>>,
    mut dots: Query<(&Dot, &mut BorderColor)>,
) {
    let Ok((e, mut row)) = rows.single_mut() else {
        return;
    };
    if !b.is_changed() && !row.is_added() {
        return;
    }
    let names = b.pages.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    if !row.is_added() && row.0 == b.kind && row.1 == names {
        for mut label in &mut labels {
            label.0 = caption(&b);
        }
        for (dot, mut color) in &mut dots {
            *color = dot_border(&b, dot.0)
        }
        return;
    }
    *row = Row(b.kind, names);
    cmd.entity(e).despawn_children().with_children(|p| {
        let env = VutEnvironment::default();
        let current = b.kind;
        spawn_dropdown(
            p,
            &env,
            current.map_or("None", Kind::label),
            94.,
            126.,
            None,
            (),
            move |menu| {
                spawn_dropdown_option(menu, "None", move |c| {
                    if current.is_some() {
                        c.trigger(Dialog::Clear)
                    }
                });
                for k in Kind::ALL {
                    spawn_dropdown_option(menu, k.label(), move |c| {
                        if current.is_none() {
                            c.trigger(Dialog::Add(k))
                        } else {
                            c.queue(CanvasAction::Board(Edit::Convert(k)));
                        }
                    });
                }
            },
        );
        let Some(kind) = current else {
            p.spawn((
                Node {
                    width: px(12),
                    height: px(12),
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                },
                BackgroundColor(Boards::color(0)),
            ));
            p.spawn((
                Text::new("Base"),
                TextFont {
                    font_size: FontSize::Px(14.),
                    ..default()
                },
            ));
            return;
        };
        button(p, "−", |c, b| {
            if b.active > 0 {
                c.trigger(Dialog::Remove)
            }
        });
        button(p, "+", move |c, _| c.trigger(Dialog::Add(kind)));
        button(p, "◀", |c, b| {
            c.queue(CanvasAction::Board(Edit::Select(
                b.active.saturating_sub(1),
            )));
        });
        let n = b.pages.len();
        p.spawn((
            Track,
            Node {
                width: px(112),
                height: px(34),
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::default(),
        ))
        .observe(
            |mut ev: On<PointerPress>,
             q: Query<(&ComputedNode, &UiGlobalTransform), With<Track>>,
             b: Res<Boards>,
             mut c: Commands| {
                ev.propagate(false);
                seek(&q, &b, &mut c, ev.pointer.location().position.x)
            },
        )
        .observe(
            |mut ev: On<PointerDrag>,
             q: Query<(&ComputedNode, &UiGlobalTransform), With<Track>>,
             b: Res<Boards>,
             mut c: Commands| {
                ev.propagate(false);
                seek(&q, &b, &mut c, ev.pointer.location().position.x)
            },
        )
        .with_children(|p| {
            p.spawn((
                Node {
                    width: percent(100),
                    height: px(2),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.33, 0.38, 0.45)),
                Pickable::IGNORE,
            ));
            for i in 0..=n {
                p.spawn((
                    Dot(i),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(100. * i as f32 / n as f32),
                        width: px(12),
                        height: px(12),
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::all(px(6)),
                        ..default()
                    },
                    BackgroundColor(Boards::color(i)),
                    dot_border(&b, i),
                    Pickable::IGNORE,
                ));
            }
        });
        button(p, "▶", |c, b| {
            c.queue(CanvasAction::Board(Edit::Select(b.active + 1)));
        });
        let names = row.1.clone();
        spawn_dropdown(
            p,
            &env,
            caption(&b),
            135.,
            180.,
            Some(260.),
            Name,
            move |menu| {
                for (i, name) in std::iter::once("Base")
                    .chain(names.iter().map(String::as_str))
                    .enumerate()
                {
                    spawn_option_with_swatch(
                        menu,
                        &format!("{i}  {name}"),
                        Some(Boards::color(i)),
                        move |c| {
                            c.queue(CanvasAction::Board(Edit::Select(i)));
                        },
                    );
                }
                spawn_dropdown_option(menu, "Rename…", |c| c.trigger(Dialog::Rename));
                spawn_dropdown_option(menu, "Duplicate…", |c| c.trigger(Dialog::Duplicate));
                for (label, offset) in [("Move left", -1), ("Move right", 1)] {
                    spawn_dropdown_option(menu, label, move |c| {
                        c.queue(move |w: &mut World| {
                            let to = w.resource::<Boards>().active.saturating_add_signed(offset);
                            CanvasAction::Board(Edit::Reorder(to)).apply(w);
                        })
                    });
                }
            },
        );
    });
}
fn seek(
    q: &Query<(&ComputedNode, &UiGlobalTransform), With<Track>>,
    b: &Boards,
    c: &mut Commands,
    x: f32,
) {
    if let Ok((node, t)) = q.single() {
        let x = (x - t.translation.x * node.inverse_scale_factor()) / 100. + 0.5;
        let i = (x.clamp(0., 1.) * b.pages.len() as f32).round() as usize;
        if i != b.active {
            c.queue(CanvasAction::Board(Edit::Select(i)));
        }
    }
}

#[derive(Event)]
struct Finish(bool);

fn open_dialog(
    ev: On<Dialog>,
    b: Res<Boards>,
    root: Res<UiRootEntity>,
    mut cmd: Commands,
    existing: Query<(), With<Popup>>,
) {
    let mode = *ev.event();
    if !existing.is_empty() || (b.active == 0 && !matches!(mode, Dialog::Add(_) | Dialog::Clear)) {
        return;
    }
    let (title, initial, ok) = match mode {
        Dialog::Add(k) => {
            let label = k.label().trim_end_matches('s');
            let mut i = b.pages.len() + 1;
            while !b.valid(&format!("{label} {i}")) {
                i += 1;
            }
            (
                format!("New {label}"),
                Some(format!("{label} {i}")),
                "Create",
            )
        }
        Dialog::Rename => ("Rename board".into(), Some(b.name(b.active).into()), "Save"),
        Dialog::Duplicate => (
            "Duplicate board".into(),
            Some(format!("{} copy", b.name(b.active))),
            "Create",
        ),
        Dialog::Remove => (format!("Delete {}?", b.name(b.active)), None, "Delete"),
        Dialog::Clear => (
            format!("Delete all {} boards? Base will be kept.", b.pages.len()),
            None,
            "Delete All",
        ),
    };
    cmd.entity(root.0).with_children(|p| {
        p.spawn((
            Popup(mode),
            BlockingModal,
            GlobalZIndex(500),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0., 0., 0., 0.45)),
            Pickable::default(),
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    width: px(354),
                    padding: UiRect::all(px(18)),
                    row_gap: px(10),
                    flex_direction: FlexDirection::Column,
                    border_radius: BorderRadius::all(px(12)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.1, 0.12, 0.16)),
            ))
            .with_children(|p| {
                p.spawn((
                    Text::new(title),
                    TextFont {
                        font_size: FontSize::Px(16.),
                        ..default()
                    },
                ));
                if let Some(initial) = initial {
                    let input = spawn_ime_input(p, initial);
                    p.commands().entity(input).insert(Input);
                    p.spawn((
                        ErrorText,
                        Text::new(""),
                        TextFont {
                            font_size: FontSize::Px(13.),
                            ..default()
                        },
                        TextColor(Color::srgb(1., 0.6, 0.45)),
                    ));
                }
                p.spawn(Node {
                    justify_content: JustifyContent::FlexEnd,
                    column_gap: px(10),
                    ..default()
                })
                .with_children(|p| {
                    button(p, "Cancel", |c, _| c.trigger(Finish(false)));
                    button(p, ok, |c, _| c.trigger(Finish(true)));
                });
            });
        });
    });
}
fn dialog_keys(
    ev: On<crate::keyboard::Keyboard>,
    popup: Query<(), With<Popup>>,
    mut cmd: Commands,
) {
    if popup.is_empty() {
        return;
    }
    match *ev.event() {
        crate::keyboard::Keyboard::Cancel => cmd.trigger(Finish(false)),
        crate::keyboard::Keyboard::Confirm => cmd.trigger(Finish(true)),
        _ => {}
    }
}
fn finish(
    ev: On<Finish>,
    mut cmd: Commands,
    b: Res<Boards>,
    popup: Query<(Entity, &Popup)>,
    input: Query<&ImeInputBox, With<Input>>,
    mut errors: Query<&mut Text, With<ErrorText>>,
) {
    let Ok((e, p)) = popup.single() else { return };
    if ev.event().0 {
        let name = input
            .single()
            .map(|i| i.value.trim().to_owned())
            .unwrap_or_default();
        if matches!(p.0, Dialog::Add(_) | Dialog::Rename | Dialog::Duplicate) && !b.valid(&name) {
            if let Ok(mut text) = errors.single_mut() {
                text.0 = "Use a unique name with letters, numbers, spaces, - or _.".into();
            }
            return;
        }
        cmd.queue(CanvasAction::Board(match p.0 {
            Dialog::Add(k) => Edit::Add(k, name),
            Dialog::Rename => Edit::Rename(name),
            Dialog::Duplicate => Edit::Duplicate(name),
            Dialog::Clear => Edit::Clear,
            Dialog::Remove => Edit::Remove,
        }));
    }
    cmd.entity(e).try_despawn();
}

#[test]
fn toolbar_rebuilds_only_when_the_menu_changes() {
    let mut app = App::new();
    app.init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Boards>()
        .add_plugins(BoardPlugin);
    let root = app.world_mut().spawn_empty().id();
    app.world_mut()
        .commands()
        .entity(root)
        .with_children(spawn_status);
    app.world_mut().flush();
    app.insert_resource(UiRootEntity(root));
    app.update();
    let world = app.world_mut();
    let window = world
        .query_filtered::<&Node, With<BoardWindow>>()
        .single(world)
        .unwrap();
    assert_eq!(
        (window.left, window.right, window.top),
        (Val::Auto, px(24), px(76))
    );
    assert_eq!(world.query::<&Row>().iter(world).count(), 1);
    world.trigger(Dialog::Add(Kind::Steps));
    world.flush();
    assert_eq!(
        world
            .query_filtered::<&ImeInputBox, With<Input>>()
            .single(world)
            .unwrap()
            .value,
        "Step 1"
    );
    world.trigger(Finish(false));
    world.insert_resource(Boards::parse("steps: {first: {}; second: {}}").unwrap());
    app.update();
    let w = app.world_mut();
    let track = w.query_filtered::<Entity, With<Track>>().single(w).unwrap();
    assert_eq!(w.query::<&Dot>().iter(w).count(), 3);
    w.resource_mut::<Boards>().active = 2;
    app.update();
    let w = app.world_mut();
    assert_eq!(
        w.query_filtered::<Entity, With<Track>>().single(w).unwrap(),
        track
    );
    assert_eq!(
        w.query_filtered::<&Text, With<Name>>().single(w).unwrap().0,
        "2/2 second"
    );
    w.trigger(Toggle);
    app.update();
    assert!(app.world().get_entity(track).is_err());
    let w = app.world_mut();
    assert_eq!(
        w.query_filtered::<&Text, With<Status>>()
            .single(w)
            .unwrap()
            .0,
        "Steps / second"
    );
    assert_eq!(
        w.query_filtered::<&BackgroundColor, With<Swatch>>()
            .single(w)
            .unwrap()
            .0,
        Boards::color(2)
    );
    w.resource_mut::<Boards>().active = 0;
    app.update();
    let w = app.world_mut();
    assert_eq!(
        w.query_filtered::<&Text, With<Status>>()
            .single(w)
            .unwrap()
            .0,
        "Base"
    );
}
