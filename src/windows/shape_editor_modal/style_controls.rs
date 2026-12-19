use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use bevy::text::FontSize;

use super::{D2_SHAPE_KINDS, ShapeEditorWindow, ShapeKindState};

pub(super) const SHAPE_COLOR_PRESETS: [(&str, Option<&str>, Color); 7] = [
    ("Auto", None, Color::srgb(0.88, 0.92, 0.98)),
    ("Purple", Some("#a855f7"), Color::srgb(0.659, 0.333, 0.969)),
    ("Blue", Some("#3b82f6"), Color::srgb(0.231, 0.510, 0.965)),
    ("Emerald", Some("#10b981"), Color::srgb(0.063, 0.725, 0.506)),
    ("Amber", Some("#f59e0b"), Color::srgb(0.961, 0.620, 0.043)),
    ("Rose", Some("#f43f5e"), Color::srgb(0.957, 0.247, 0.369)),
    ("Cyan", Some("#06b6d4"), Color::srgb(0.024, 0.714, 0.831)),
];

pub(super) const SHAPE_WIDTH_PRESETS: [(&str, Option<u8>); 4] = [
    ("Auto", None),
    ("2", Some(2)),
    ("4", Some(4)),
    ("6", Some(6)),
];

pub(super) const SHAPE_DASH_PRESETS: [(&str, Option<u8>); 3] =
    [("Solid", None), ("Dash", Some(5)), ("Dot", Some(2))];

pub(super) const SHAPE_RADIUS_PRESETS: [(&str, Option<u8>); 4] = [
    ("0", None),
    ("4", Some(4)),
    ("8", Some(8)),
    ("16", Some(16)),
];

#[derive(Component, Clone)]
pub(super) struct FillColorBtn(pub Option<String>);

#[derive(Component, Clone)]
pub(super) struct StrokeColorBtn(pub Option<String>);

#[derive(Component, Clone, Copy)]
pub(super) struct StrokeWidthBtn(pub Option<u8>);

#[derive(Component, Clone, Copy)]
pub(super) struct StrokeDashBtn(pub Option<u8>);

#[derive(Component, Clone, Copy)]
pub(super) struct BorderRadiusBtn(pub Option<u8>);

#[derive(Component)]
pub(super) struct ShadowCheckBtn;

#[derive(Component)]
pub(super) struct ShadowCheckMark;

#[derive(Component)]
pub(super) struct ThreeDCheckBtn;

#[derive(Component)]
pub(super) struct ThreeDCheckMark;
pub(super) fn spawn_shape_style_controls(wrap: &mut ChildSpawnerCommands) {
    // 1. Fill & Stroke Color
    wrap.spawn(Node {
        width: Val::Percent(100.0),
        flex_direction: FlexDirection::Row,
        justify_content: JustifyContent::SpaceBetween,
        column_gap: Val::Px(12.0),
        ..default()
    })
    .with_children(|row| {
        spawn_swatch_group(row, "Fill Color", true);
        spawn_swatch_group(row, "Stroke Color", false);
    });

    // 2. Stroke Width & Stroke Dash
    wrap.spawn(Node {
        width: Val::Percent(100.0),
        flex_direction: FlexDirection::Row,
        justify_content: JustifyContent::SpaceBetween,
        column_gap: Val::Px(12.0),
        ..default()
    })
    .with_children(|row| {
        row.spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|col| {
            col.spawn(label_text("Stroke Width"));
            col.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|grp| {
                for (lbl, val) in SHAPE_WIDTH_PRESETS {
                    grp.spawn((StrokeWidthBtn(val), pill_btn_node()))
                        .with_children(|b| {
                            b.spawn(btn_text(lbl));
                        })
                        .observe(on_pick_width);
                }
            });
        });

        row.spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|col| {
            col.spawn(label_text("Border Style"));
            col.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|grp| {
                for (lbl, val) in SHAPE_DASH_PRESETS {
                    grp.spawn((StrokeDashBtn(val), pill_btn_node()))
                        .with_children(|b| {
                            b.spawn(btn_text(lbl));
                        })
                        .observe(on_pick_dash);
                }
            });
        });
    });

    // 3. Border Radius + Shadow / 3D Checkbox
    wrap.spawn(Node {
        width: Val::Percent(100.0),
        flex_direction: FlexDirection::Row,
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::FlexEnd,
        column_gap: Val::Px(10.0),
        ..default()
    })
    .with_children(|row| {
        row.spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|col| {
            col.spawn(label_text("Radius"));
            col.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|grp| {
                for (lbl, val) in SHAPE_RADIUS_PRESETS {
                    grp.spawn((BorderRadiusBtn(val), pill_btn_node()))
                        .with_children(|b| {
                            b.spawn(btn_text(lbl));
                        })
                        .observe(on_pick_radius);
                }
            });
        });

        row.spawn(Node {
            flex_direction: FlexDirection::Row,
            column_gap: Val::Px(6.0),
            ..default()
        })
        .with_children(|checks| {
            let shadow_ent = spawn_checkbox(checks, "Shadow", ShadowCheckBtn, ShadowCheckMark);
            checks
                .commands()
                .entity(shadow_ent)
                .observe(on_toggle_shadow);

            let threed_ent = spawn_checkbox(checks, "3D", ThreeDCheckBtn, ThreeDCheckMark);
            checks.commands().entity(threed_ent).observe(on_toggle_3d);
        });
    });
}
fn spawn_swatch_group(parent: &mut ChildSpawnerCommands, title: &str, is_fill: bool) {
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|col| {
            col.spawn(label_text(title));
            col.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(5.0),
                ..default()
            })
            .with_children(|swatches| {
                for (_name, hex_opt, col_val) in SHAPE_COLOR_PRESETS {
                    let owned = hex_opt.map(str::to_string);
                    let mut cmd = swatches.spawn((
                        Node {
                            width: Val::Px(22.0),
                            height: Val::Px(22.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border_radius: BorderRadius::all(Val::Px(11.0)),
                            border: UiRect::all(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(col_val),
                        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.16)),
                        Pickable::default(),
                    ));
                    if hex_opt.is_none() {
                        cmd.with_children(|b| {
                            b.spawn((
                                Text::new("A"),
                                TextFont {
                                    font_size: FontSize::Px(10.0),
                                    ..default()
                                },
                                TextColor(Color::srgb(0.1, 0.12, 0.16)),
                                Pickable::IGNORE,
                            ));
                        });
                    }
                    if is_fill {
                        cmd.insert(FillColorBtn(owned)).observe(on_pick_fill);
                    } else {
                        cmd.insert(StrokeColorBtn(owned)).observe(on_pick_stroke);
                    }
                }
            });
        });
}

fn spawn_checkbox<B: Component, M: Component>(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    btn_comp: B,
    mark_comp: M,
) -> Entity {
    parent
        .spawn((
            btn_comp,
            Node {
                height: Val::Px(28.0),
                padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(5.0),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.05)),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.16)),
            Pickable::default(),
        ))
        .with_children(|chk| {
            chk.spawn((
                Node {
                    width: Val::Px(13.0),
                    height: Val::Px(13.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(Val::Px(3.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.08, 0.10, 0.14, 0.9)),
                BorderColor::all(Color::srgba(0.45, 0.72, 1.0, 0.75)),
                Pickable::IGNORE,
            ))
            .with_children(|b| {
                b.spawn((
                    mark_comp,
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(10.5),
                        ..default()
                    },
                    TextColor(Color::srgb(0.40, 0.85, 1.0)),
                    Pickable::IGNORE,
                ));
            });
            chk.spawn(btn_text(label));
        })
        .id()
}

fn label_text(txt: &str) -> impl Bundle {
    (
        Text::new(txt),
        TextFont {
            font_size: FontSize::Px(12.0),
            ..default()
        },
        TextColor(Color::srgb(0.72, 0.76, 0.84)),
    )
}

fn btn_text(txt: &str) -> impl Bundle {
    (
        Text::new(txt),
        TextFont {
            font_size: FontSize::Px(11.5),
            ..default()
        },
        TextColor(Color::WHITE),
        Pickable::IGNORE,
    )
}

fn pill_btn_node() -> impl Bundle {
    (
        Node {
            padding: UiRect::axes(Val::Px(7.0), Val::Px(4.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(Val::Px(5.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.05)),
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.14)),
        Pickable::default(),
    )
}
fn on_pick_fill(
    mut click: On<PointerClick>,
    q: Query<&FillColorBtn>,
    mut win_q: Query<&mut ShapeEditorWindow>,
) {
    click.propagate(false);
    if let (Ok(btn), Ok(mut win)) = (q.get(click.entity), win_q.single_mut()) {
        win.draft_style.fill = btn.0.clone();
    }
}

fn on_pick_stroke(
    mut click: On<PointerClick>,
    q: Query<&StrokeColorBtn>,
    mut win_q: Query<&mut ShapeEditorWindow>,
) {
    click.propagate(false);
    if let (Ok(btn), Ok(mut win)) = (q.get(click.entity), win_q.single_mut()) {
        win.draft_style.stroke = btn.0.clone();
    }
}

fn on_pick_width(
    mut click: On<PointerClick>,
    q: Query<&StrokeWidthBtn>,
    mut win_q: Query<&mut ShapeEditorWindow>,
) {
    click.propagate(false);
    if let (Ok(btn), Ok(mut win)) = (q.get(click.entity), win_q.single_mut()) {
        win.draft_style.stroke_width = btn.0;
    }
}

fn on_pick_dash(
    mut click: On<PointerClick>,
    q: Query<&StrokeDashBtn>,
    mut win_q: Query<&mut ShapeEditorWindow>,
) {
    click.propagate(false);
    if let (Ok(btn), Ok(mut win)) = (q.get(click.entity), win_q.single_mut()) {
        win.draft_style.stroke_dash = btn.0;
    }
}

fn on_pick_radius(
    mut click: On<PointerClick>,
    q: Query<&BorderRadiusBtn>,
    mut win_q: Query<&mut ShapeEditorWindow>,
) {
    click.propagate(false);
    if let (Ok(btn), Ok(mut win)) = (q.get(click.entity), win_q.single_mut()) {
        win.draft_style.border_radius = btn.0;
    }
}

fn on_toggle_shadow(mut click: On<PointerClick>, mut win_q: Query<&mut ShapeEditorWindow>) {
    click.propagate(false);
    if let Ok(mut win) = win_q.single_mut() {
        win.draft_style.shadow = !win.draft_style.shadow;
    }
}

fn on_toggle_3d(
    mut click: On<PointerClick>,
    mut win_q: Query<(&mut ShapeEditorWindow, &ShapeKindState)>,
) {
    click.propagate(false);
    if let Ok((mut win, kind_state)) = win_q.single_mut() {
        let kind = D2_SHAPE_KINDS
            .get(kind_state.0)
            .copied()
            .unwrap_or("rectangle");
        if matches!(kind, "rectangle" | "square") {
            win.draft_style.three_d = !win.draft_style.three_d;
        }
    }
}

pub(super) fn sync_shape_style_visuals(
    mut win_q: Query<(&mut ShapeEditorWindow, &ShapeKindState)>,
    mut controls: ParamSet<(
        Query<(&FillColorBtn, &mut BorderColor)>,
        Query<(&StrokeColorBtn, &mut BorderColor)>,
        Query<(&StrokeWidthBtn, &mut BackgroundColor, &mut BorderColor)>,
        Query<(&StrokeDashBtn, &mut BackgroundColor, &mut BorderColor)>,
        Query<(&BorderRadiusBtn, &mut BackgroundColor, &mut BorderColor)>,
    )>,
    mut shadow_mark: Query<&mut Text, (With<ShadowCheckMark>, Without<ThreeDCheckMark>)>,
    mut threed_mark: Query<&mut Text, (With<ThreeDCheckMark>, Without<ShadowCheckMark>)>,
    mut threed_btn: Query<&mut Visibility, With<ThreeDCheckBtn>>,
) {
    let Ok((mut win, kind_state)) = win_q.single_mut() else {
        return;
    };
    let kind = D2_SHAPE_KINDS
        .get(kind_state.0)
        .copied()
        .unwrap_or("rectangle");
    let allows_3d = matches!(kind, "rectangle" | "square");
    if !allows_3d && win.draft_style.three_d {
        win.draft_style.three_d = false;
    }
    if let Ok(mut vis) = threed_btn.single_mut() {
        *vis = if allows_3d {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }

    for (btn, mut b) in &mut controls.p0() {
        *b = BorderColor::all(if btn.0 == win.draft_style.fill {
            Color::WHITE
        } else {
            Color::srgba(1.0, 1.0, 1.0, 0.16)
        });
    }
    for (btn, mut b) in &mut controls.p1() {
        *b = BorderColor::all(if btn.0 == win.draft_style.stroke {
            Color::WHITE
        } else {
            Color::srgba(1.0, 1.0, 1.0, 0.16)
        });
    }

    let apply_pill = |active: bool, bg: &mut BackgroundColor, bd: &mut BorderColor| {
        if active {
            bg.0 = Color::srgba(0.22, 0.45, 0.78, 0.45);
            *bd = BorderColor::all(Color::srgba(0.40, 0.75, 1.0, 0.90));
        } else {
            bg.0 = Color::srgba(1.0, 1.0, 1.0, 0.05);
            *bd = BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.14));
        }
    };

    for (btn, mut bg, mut bd) in &mut controls.p2() {
        apply_pill(btn.0 == win.draft_style.stroke_width, &mut bg, &mut bd);
    }
    for (btn, mut bg, mut bd) in &mut controls.p3() {
        apply_pill(btn.0 == win.draft_style.stroke_dash, &mut bg, &mut bd);
    }
    for (btn, mut bg, mut bd) in &mut controls.p4() {
        apply_pill(btn.0 == win.draft_style.border_radius, &mut bg, &mut bd);
    }

    if let Ok(mut t) = shadow_mark.single_mut() {
        t.0 = if win.draft_style.shadow {
            "✓".into()
        } else {
            String::new()
        };
    }
    if let Ok(mut t) = threed_mark.single_mut() {
        t.0 = if win.draft_style.three_d {
            "✓".into()
        } else {
            String::new()
        };
    }
}
