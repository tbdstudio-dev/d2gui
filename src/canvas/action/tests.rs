use super::*;
use CanvasAction::*;
use bevy::ecs::system::RunSystemOnce;

fn setup() -> World {
    let mut world = World::new();
    world.init_resource::<History>();
    world.init_resource::<DragState>();
    world.init_resource::<CanvasToolMode>();
    world.init_resource::<D2SourceState>();
    world.init_resource::<Assets<Mesh>>();
    world.init_resource::<Assets<ColorMaterial>>();
    world
        .run_system_once(super::super::setup_shape_assets)
        .unwrap();
    world
        .run_system_once(super::super::setup_arrow_assets)
        .unwrap();
    world
}
fn shape(w: &mut World, id: &str) -> (Entity, Vec2) {
    w.query::<(Entity, &CanvasShape, &Transform)>()
        .iter(w)
        .find(|(_, s, _)| s.id == id)
        .map(|(e, _, t)| (e, t.translation.truncate()))
        .unwrap()
}
fn check_arrow(w: &mut World, ids: &[&str]) {
    let arrow = w.query::<&CanvasArrow>().single(w).unwrap();
    assert_eq!(arrow.nodes.len(), ids.len());
    for (n, id) in arrow.nodes.iter().zip(ids) {
        assert_eq!(&w.get::<CanvasShape>(n.entity).unwrap().id, id);
    }
}
#[test]
fn move_delete_restore_and_redo() {
    let mut w = setup();
    Import(import::parse("a -> b").unwrap()).apply(&mut w);
    let (e, from) = shape(&mut w, "a");
    let to = Vec2::new(112., -43.);
    let code = w.resource::<D2SourceState>().code.clone();
    Move {
        id: "a".into(),
        from,
        to,
    }
    .apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, code);
    DeleteShape(e).apply(&mut w);
    assert_eq!(w.query::<&CanvasArrow>().iter(&w).count(), 0);
    Undo.apply(&mut w);
    assert_eq!(shape(&mut w, "a").1, to);
    check_arrow(&mut w, &["a", "b"]);
    Undo.apply(&mut w);
    assert_eq!(shape(&mut w, "a").1, from);
    Redo.apply(&mut w);
    assert_eq!(shape(&mut w, "a").1, to);
    Redo.apply(&mut w);
    assert_eq!(w.query::<&CanvasShape>().iter(&w).count(), 1);
}

#[test]
fn preview_cancel_save_and_branch() {
    let mut w = setup();
    Import(import::parse("a: original").unwrap()).apply(&mut w);
    let (e, _) = shape(&mut w, "a");
    let mut s = w.get::<CanvasShape>(e).unwrap().clone();
    s.label = "first".into();
    PreviewShape(e, s.clone()).apply(&mut w);
    Cancel.apply(&mut w);
    assert_eq!(w.resource::<History>().cursor, 1);
    let (e, _) = shape(&mut w, "a");
    assert_eq!(w.get::<CanvasShape>(e).unwrap().label, "original");
    PreviewShape(e, s.clone()).apply(&mut w);
    s.label = "second".into();
    PreviewShape(e, s).apply(&mut w);
    Save.apply(&mut w);
    assert_eq!(w.resource::<History>().cursor, 2);
    Undo.apply(&mut w);
    assert!(w.resource::<D2SourceState>().code.contains("original"));
    Layout(LayoutSettings {
        direction: Some(D2Direction::Right),
        ..default()
    })
    .apply(&mut w);
    assert!(!w.resource::<History>().can_redo());
}

#[test]
fn queued_actions_and_import_are_atomic() {
    let mut w = setup();
    let mut q = bevy::ecs::world::CommandQueue::default();
    q.push(Import(import::parse("a -> b -> c").unwrap()));
    q.push(Theme(3));
    q.push(ToggleSketch);
    q.apply(&mut w);
    let (e, _) = shape(&mut w, "b");
    DeleteShape(e).apply(&mut w);
    assert_eq!(w.query::<&CanvasArrow>().iter(&w).count(), 0);
    Undo.apply(&mut w);
    check_arrow(&mut w, &["a", "b", "c"]);
    assert!(import::parse("a -- ").is_none());
    assert!(import::parse("a -- b").is_some());
    check_arrow(&mut w, &["a", "b", "c"]);
    Undo.apply(&mut w);
    assert_eq!(
        w.query::<&CanvasVars>()
            .single(&w)
            .unwrap()
            .get_d2_config("sketch"),
        None
    );
    Undo.apply(&mut w);
    assert!(w.query::<&CanvasVars>().iter(&w).next().is_none());
    Undo.apply(&mut w);
    assert_eq!(w.query::<&CanvasShape>().iter(&w).count(), 0);
}

#[test]
fn deleting_an_endpoint_removes_whole_chains_but_keeps_independent_arrows() {
    let mut w = setup();
    Import(import::parse("a -> b -> c\nc -> b -> a\nb -> c").unwrap()).apply(&mut w);
    let (a, _) = shape(&mut w, "a");
    DeleteShape(a).apply(&mut w);
    check_arrow(&mut w, &["b", "c"]);
    assert_eq!(w.resource::<D2SourceState>().code.matches("->").count(), 1);
    Undo.apply(&mut w);
    assert_eq!(w.query::<&CanvasArrow>().iter(&w).count(), 3);
    Redo.apply(&mut w);
    check_arrow(&mut w, &["b", "c"]);
}

#[test]
fn drag_events_commit_once_and_shortcuts_restore_position() {
    use bevy::{
        camera::NormalizedRenderTarget,
        picking::{
            backend::HitData,
            events::{Pointer, PointerDrag, PointerDragEnd, PointerDragStart},
            pointer::{Location, PointerId},
        },
    };
    let mut w = setup();
    Import(import::parse("a: A").unwrap()).apply(&mut w);
    let (entity, from) = shape(&mut w, "a");
    let pointer = Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::ZERO,
        },
    );
    let button = PointerButton::Primary;
    w.trigger(PointerDragStart {
        entity,
        pointer: pointer.clone(),
        button,
        hit: HitData::new(Entity::PLACEHOLDER, 0., None, None),
    });
    let delta = Vec2::new(5., 8.);
    for i in 1..=4 {
        w.trigger(PointerDrag {
            entity,
            pointer: pointer.clone(),
            button,
            delta,
            distance: delta * i as f32,
        });
    }
    assert_eq!(w.resource::<History>().cursor, 1);
    w.trigger(PointerDragEnd {
        entity,
        pointer,
        button,
        distance: delta * 4.,
    });
    w.flush();
    assert_eq!(w.resource::<History>().cursor, 2);
    let to = from + Vec2::new(20., -32.);
    assert_eq!(shape(&mut w, "a").1, to);
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::SuperLeft);
    keys.press(KeyCode::KeyZ);
    w.insert_resource(keys);
    w.add_observer(on_history_keyboard);
    w.run_system_once(crate::keyboard::dispatch_keyboard)
        .unwrap();
    assert_eq!(shape(&mut w, "a").1, from);
    w.resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::ShiftLeft);
    w.run_system_once(crate::keyboard::dispatch_keyboard)
        .unwrap();
    assert_eq!(shape(&mut w, "a").1, to);
}

#[test]
fn add_connect_edit_delete_arrow() {
    let mut w = setup();
    for id in ["a", "b"] {
        AddShape {
            shape: CanvasShape::new(id.into(), id.into(), Default::default()),
            position: Vec2::ZERO,
        }
        .apply(&mut w);
    }
    let nodes = ["a", "b"].map(|id| ArrowNode {
        shape_id: id.into(),
        entity: shape(&mut w, id).0,
    });
    Connect(nodes.to_vec()).apply(&mut w);
    let (e, arrow) = w.query::<(Entity, &CanvasArrow)>().single(&w).unwrap();
    let mut edited = arrow.clone();
    edited.label = Some("new".into());
    PreviewArrow(e, edited).apply(&mut w);
    Save.apply(&mut w);
    DeleteArrow(e).apply(&mut w);
    Undo.apply(&mut w);
    check_arrow(&mut w, &["a", "b"]);
    assert_eq!(
        w.query::<&CanvasArrow>()
            .single(&w)
            .unwrap()
            .label
            .as_deref(),
        Some("new")
    );
    Undo.apply(&mut w);
    assert!(
        w.query::<&CanvasArrow>()
            .single(&w)
            .unwrap()
            .label
            .is_none()
    );
    Undo.apply(&mut w);
    assert_eq!(w.query::<&CanvasArrow>().iter(&w).count(), 0);
    Undo.apply(&mut w);
    assert_eq!(w.query::<&CanvasShape>().iter(&w).count(), 1);
}

#[test]
fn document_round_trip_preserves_layout_styles_loops_and_raw_source() {
    let mut w = setup();
    Import(import::parse("a -> b -> a").unwrap()).apply(&mut w);
    Layout(LayoutSettings {
        direction: Some(D2Direction::Left),
        ..default()
    })
    .apply(&mut w);
    Theme(3).apply(&mut w);
    let (old_a, _) = shape(&mut w, "a");
    w.get_mut::<Transform>(old_a).unwrap().translation = Vec3::new(15., -30., 70.);
    let crate::canvas::shape::ShapeKind::Basic(b) =
        &mut w.get_mut::<CanvasShape>(old_a).unwrap().into_inner().kind
    else {
        panic!()
    };
    b.style.fill = Some("#336699".into());
    {
        let mut arrow = w.query::<&mut CanvasArrow>().single_mut(&mut w).unwrap();
        arrow.direction = arrow::ArrowDirection::Bidirectional;
        arrow.style.stroke_width = Some(4);
        arrow.label = Some("loop".into());
    }
    w.resource_mut::<D2SourceState>().code = "# keep this comment\na -> b -> a".into();
    let document = CanvasDocument::capture(&mut w);
    assert_eq!(document.arrows[0].shape_ids, ["a", "b", "a"]);
    document.clone().restore(&mut w);
    assert_ne!(old_a, shape(&mut w, "a").0);
    check_arrow(&mut w, &["a", "b", "a"]);
    assert_eq!(CanvasDocument::capture(&mut w), document);
}

#[test]
fn class_and_table_survive_import_edit_history_and_reload() {
    let mut w = setup();
    let input = r#"MyClass -> my_table
MyClass: {
    shape: class
    field: "[]string"
    method(a uint64): (x, y int)
}
my_table: {
    shape: sql-table
    # The id field becomes a map {type: int; constraint: primary-key}
    id: int {constraint: primary-key}
    last_updated: timestamp with time zone
}"#;
    Import(import::parse(input).unwrap()).apply(&mut w);
    let (e, _) = shape(&mut w, "MyClass");
    let class = w.get::<CanvasShape>(e).unwrap().clone();
    use crate::canvas::shape::{ClassMember, ShapeKind};
    let ShapeKind::Class(c) = &class.kind else {
        panic!()
    };
    let [ClassMember::Field(field), ClassMember::Method(method)] = c.members.as_slice() else {
        panic!()
    };
    assert_eq!(field.ty, "[]string");
    assert_eq!(method.signature, "method(a uint64)");
    assert_eq!(method.return_type, "(x, y int)");
    let (t, _) = shape(&mut w, "my_table");
    let mut table = w.get::<CanvasShape>(t).unwrap().clone();
    let ShapeKind::SqlTable(t_data) = &mut table.kind else {
        panic!()
    };
    assert_eq!(t_data.columns.len(), 2);
    assert_eq!(t_data.columns[0].constraint.as_deref(), Some("primary-key"));
    assert_eq!(t_data.columns[1].ty, "timestamp with time zone");
    let source = w.resource::<D2SourceState>().code.clone();
    assert!(source.contains("field: \"[]string\""));
    assert!(source.contains("id: int {constraint: primary-key}"));
    t_data.columns[1].name = "modified".into();
    PreviewShape(t, table.clone()).apply(&mut w);
    Save.apply(&mut w);
    Undo.apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, source);
    Redo.apply(&mut w);
    let code = w.resource::<D2SourceState>().code.clone();
    assert!(code.contains("modified: timestamp with time zone"));
    let mut reloaded = setup();
    Import(import::parse(&code.replace("sql-table", "sql_table")).unwrap()).apply(&mut reloaded);
    let (a, _) = shape(&mut reloaded, "MyClass");
    let (b, _) = shape(&mut reloaded, "my_table");
    assert_eq!(reloaded.get::<CanvasShape>(a), Some(&class));
    assert_eq!(reloaded.get::<CanvasShape>(b), Some(&table));
    check_arrow(&mut reloaded, &["MyClass", "my_table"]);
}

fn bounds(w: &mut World, key: &str) -> (Vec2, Vec2) {
    let (e, pos) = shape(w, key);
    (pos, w.get::<CanvasShape>(e).unwrap().size)
}
#[test]
fn container_membership_and_drag_are_reversible() {
    let mut w = setup();
    Import(import::parse("net: Network\napi: API\ndb: Database\napi -> db").unwrap()).apply(&mut w);
    let before = CanvasDocument::capture(&mut w);
    let (api, _) = shape(&mut w, "api");
    SetParent(api, Some("net".into())).apply(&mut w);
    assert!(w.resource::<D2SourceState>().code.contains("net.api -> db"));
    Cancel.apply(&mut w);
    assert_eq!(CanvasDocument::capture(&mut w).shapes, before.shapes);
    for key in ["api", "db"] {
        SetParent(shape(&mut w, key).0, Some("net".into())).apply(&mut w);
        Save.apply(&mut w);
    }
    let (from, size) = bounds(&mut w, "net");
    let (_, a) = shape(&mut w, "api");
    let (_, b) = shape(&mut w, "db");
    assert!(size.x > 260. && a.x < b.x);
    let delta = Vec2::new(107., -82.);
    Move {
        id: "net".into(),
        from,
        to: from + delta,
    }
    .apply(&mut w);
    assert_eq!(shape(&mut w, "api").1, a + delta);
    assert_eq!(shape(&mut w, "db").1, b + delta);
    Undo.apply(&mut w);
    assert_eq!(shape(&mut w, "api").1, a);
    Move {
        id: "api".into(),
        from: a,
        to: a - Vec2::X * 90.,
    }
    .apply(&mut w);
    assert!(bounds(&mut w, "net").1.x > size.x);
    Undo.apply(&mut w);
    assert_eq!(bounds(&mut w, "net"), (from, size));
    SetParent(shape(&mut w, "db").0, None).apply(&mut w);
    Save.apply(&mut w);
    assert!(bounds(&mut w, "net").1.x < size.x);
    SetParent(shape(&mut w, "api").0, None).apply(&mut w);
    Save.apply(&mut w);
    assert_eq!(bounds(&mut w, "net").1, shape::DEFAULT_SHAPE_SIZE);
    Undo.apply(&mut w);
    assert!(w.resource::<D2SourceState>().code.contains("net.api -> db"));
    Redo.apply(&mut w);
    check_arrow(&mut w, &["api", "db"]);
}

#[test]
fn nested_import_prevents_cycles_and_promotes_children_on_delete() {
    let mut w = setup();
    Import(import::parse("outer: {inner: {api: {shape: class; f(): bool}; db: {shape: sql-table; id: int}; api -> db}}\nclient -> outer.inner.api\nouter.inner -> client").unwrap()).apply(&mut w);
    let code = w.resource::<D2SourceState>().code.clone();
    assert!(code.contains("outer.inner.api -> outer.inner.db"), "{code}");
    let (outer, _) = shape(&mut w, "outer");
    let (inner, _) = shape(&mut w, "inner");
    let (client, _) = shape(&mut w, "client");
    SetParent(outer, Some("inner".into())).apply(&mut w);
    SetParent(client, Some("db".into())).apply(&mut w);
    SetParent(client, Some("api".into())).apply(&mut w);
    assert!(!w.resource::<History>().is_previewing());
    assert!(
        w.get::<Transform>(outer).unwrap().translation.z
            < w.get::<Transform>(inner).unwrap().translation.z
    );
    DeleteShape(inner).apply(&mut w);
    let promoted = w.resource::<D2SourceState>().code.clone();
    assert!(promoted.contains("outer.api -> outer.db"));
    assert!(promoted.contains("client -> outer.api"));
    assert_eq!(w.query::<&CanvasArrow>().iter(&w).count(), 2);
    Undo.apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, code);
    let mut fresh = setup();
    Import(import::parse(&code).unwrap()).apply(&mut fresh);
    assert_eq!(fresh.query::<&CanvasArrow>().iter(&fresh).count(), 3);
    assert!(
        fresh
            .resource::<D2SourceState>()
            .code
            .contains("client -> outer.inner.api")
    );
}

#[test]
fn paths_with_repeated_local_ids_remain_distinct() {
    let mut w = setup();
    Import(import::parse("one: {api: First}\ntwo: {api: Second}\none.api -> two.api").unwrap())
        .apply(&mut w);
    let arrow = w.query::<&CanvasArrow>().single(&w).unwrap();
    for (node, expected) in arrow.nodes.iter().zip(["First", "Second"]) {
        assert_eq!(w.get::<CanvasShape>(node.entity).unwrap().label, expected);
    }
}

#[test]
fn detaching_avoids_neighbors_and_keeps_edge_style() {
    let mut w = setup();
    Import(
        import::parse("net: {api: API}\nother: Other\nnet.api <-> other {style.stroke-width: 4}")
            .unwrap(),
    )
    .apply(&mut w);
    SetParent(shape(&mut w, "api").0, None).apply(&mut w);
    Save.apply(&mut w);
    let (a, size) = bounds(&mut w, "api");
    let (b, other) = bounds(&mut w, "other");
    assert!(!(a - b).abs().cmplt((size + other) * 0.5).all());
    let code = &w.resource::<D2SourceState>().code;
    assert!(
        code.contains("api <-> other {") && code.contains("style.stroke-width: 4"),
        "{code}"
    );
}

#[test]
fn removing_middle_member_closes_gap_in_nested_rows() {
    let mut w = setup();
    Import(import::parse("outer: {row: {a: A; b: B; group: {c: C}}; tail: Tail}\nouter.row.a -> outer.row.group.c").unwrap()).apply(&mut w);
    let original = bounds(&mut w, "outer");
    let row = bounds(&mut w, "row");
    let c = shape(&mut w, "c").1;
    let group = shape(&mut w, "group").1;
    let offset = c - group;
    let removed = shape(&mut w, "b").0;
    SetParent(removed, None).apply(&mut w);
    Save.apply(&mut w);
    let compact = bounds(&mut w, "outer");
    assert!(bounds(&mut w, "row").1.x < row.1.x);
    assert!(compact.1.x < original.1.x);
    assert_eq!(shape(&mut w, "c").1 - shape(&mut w, "group").1, offset);
    assert!(shape(&mut w, "c").1.x < c.x);
    check_arrow(&mut w, &["a", "c"]);
    Undo.apply(&mut w);
    assert_eq!(bounds(&mut w, "outer"), original);
    assert_eq!(shape(&mut w, "c").1, c);
    Redo.apply(&mut w);
    assert_eq!(bounds(&mut w, "outer"), compact);
}

#[test]
fn removing_member_preserves_manual_spacing() {
    let mut w = setup();
    Import(import::parse("row: {a: A; b: B; c: C}").unwrap()).apply(&mut w);
    let from = shape(&mut w, "c").1;
    let to = from + Vec2::new(60., 12.);
    Move {
        id: "c".into(),
        from,
        to,
    }
    .apply(&mut w);
    DeleteShape(shape(&mut w, "b").0).apply(&mut w);
    assert_eq!(shape(&mut w, "c").1, to);
}

#[test]
fn markdown_text_survives_edit_history_and_nested_reload() {
    use crate::canvas::shape::{ShapeKind, TextFormat};
    let mut w = setup();
    let input = "heading: ||md\n  # 架構圖\n\n  - A | B\n  - {x: y}; a -> b\n|| {near: top-center}\nnet: Network\nheading -> net";
    Import(import::parse(input).unwrap()).apply(&mut w);
    let (e, _) = shape(&mut w, "heading");
    let mut heading = w.get::<CanvasShape>(e).unwrap().clone();
    assert_eq!(heading.label, "# 架構圖\n\n- A | B\n- {x: y}; a -> b");
    let ShapeKind::Text(t) = &heading.kind else {
        panic!()
    };
    assert_eq!(t.format, TextFormat::Block("md".into()));
    assert_eq!(t.near.as_deref(), Some("top-center"));
    heading.label.push_str("\n- C || D");
    PreviewShape(e, heading.clone()).apply(&mut w);
    Save.apply(&mut w);
    let code = w.resource::<D2SourceState>().code.clone();
    assert!(code.contains("|||md"));
    SetParent(e, Some("net".into())).apply(&mut w);
    Save.apply(&mut w);
    let nested = w.resource::<D2SourceState>().code.clone();
    assert!(!nested.contains("near:"));
    Undo.apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, code);
    Redo.apply(&mut w);
    let mut fresh = setup();
    Import(import::parse(&nested).unwrap()).apply(&mut fresh);
    let note = shape(&mut fresh, "heading").0;
    let s = fresh.get::<CanvasShape>(note).unwrap();
    assert_eq!(s.label, heading.label);
    assert_eq!(s.parent_id.as_deref(), Some("net"));
    check_arrow(&mut fresh, &["heading", "net"]);
}

#[test]
fn plain_text_preserves_quotes_braces_and_line_breaks() {
    use crate::canvas::shape::ShapeKind;
    let mut w = setup();
    let note = CanvasShape::new(
        "note".into(),
        "A: {x}; \"測試\"\n# second line".into(),
        ShapeKind::from_d2("text"),
    );
    Import(import::parse(&note.to_string()).unwrap()).apply(&mut w);
    let e = shape(&mut w, "note").0;
    assert_eq!(w.get::<CanvasShape>(e), Some(&note));
}

#[test]
fn text_style_round_trip_and_history() {
    use crate::canvas::shape::ShapeKind;
    for input in [
        r##"note: "Hello" {shape: text; style: {font-color: "#cc3344"; font-size: 28; bold: true; italic: false; underline: true}}"##,
        "note: |md\n  # Hello\n| {near: top-center; style.font-color: \"#cc3344\"; style.font-size: 28; style.bold: true; style.italic: false; style.underline: true}",
    ] {
        let mut w = setup();
        Import(import::parse(input).unwrap()).apply(&mut w);
        let e = shape(&mut w, "note").0;
        let original = w.get::<CanvasShape>(e).unwrap().clone();
        let mut next = original.clone();
        let ShapeKind::Text(t) = &mut next.kind else {
            panic!()
        };
        assert_eq!(next.font.color.as_deref(), Some("#cc3344"));
        assert_eq!(next.font.size, Some(28));
        assert_eq!(t.style.bold, Some(true));
        assert_eq!(t.style.italic, Some(false));
        assert_eq!(t.style.underline, Some(true));
        next.font.size = Some(42);
        next.font.color = None;
        PreviewShape(e, next.clone()).apply(&mut w);
        Save.apply(&mut w);
        Undo.apply(&mut w);
        let e = shape(&mut w, "note").0;
        assert_eq!(w.get::<CanvasShape>(e), Some(&original));
        Redo.apply(&mut w);
        let source = &w.resource::<D2SourceState>().code;
        assert!(!source.contains("font-color"));
        let mut fresh = setup();
        Import(import::parse(source).unwrap()).apply(&mut fresh);
        let e = shape(&mut fresh, "note").0;
        assert_eq!(fresh.get::<CanvasShape>(e), Some(&next));
    }
}

#[test]
fn block_languages_round_trip_without_parsing_their_contents_as_d2() {
    use crate::canvas::shape::{ShapeKind, TextFormat};
    for &(tag, _) in TextFormat::LANGUAGES {
        let mut w = setup();
        let body = match tag {
            "latex" => r"\frac{a}{b} + \sqrt{x}",
            "sql" => "SELECT a, b FROM logs;\n-- a -> b",
            "md" => "# Heading\n\n- a | b",
            _ => "fn demo() {\n    // a -> b; {x: y}\n    let x = a || b;\n}",
        };
        let mut note = CanvasShape::new("note".into(), body.into(), ShapeKind::from_d2("text"));
        let ShapeKind::Text(text) = &mut note.kind else {
            panic!()
        };
        text.format = TextFormat::Block(tag.into());
        text.near = Some("bottom-left".into());
        note.font.size = Some(18);
        let code = note.to_string();
        Import(import::parse(&code).unwrap()).apply(&mut w);
        let e = shape(&mut w, "note").0;
        assert_eq!(w.get::<CanvasShape>(e), Some(&note), "{code}");
        assert_eq!(w.query::<&CanvasShape>().iter(&w).count(), 1);
        assert_eq!(w.query::<&CanvasArrow>().iter(&w).count(), 0);
    }
}

#[test]
fn scoped_layout_import_history_and_defaults() {
    let mut w = setup();
    Import(
        import::parse("layout: auto; direction: right; box: {layout: grid; direction: left; a; b}")
            .unwrap(),
    )
    .apply(&mut w);
    let code = w.resource::<D2SourceState>().code.clone();
    assert!(code.starts_with("layout: auto\ndirection: right"));
    assert!(code.contains("  layout: grid\n  direction: left"));
    Import(import::parse(&code).unwrap()).apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, code);
    Layout(LayoutSettings {
        layout: Some(D2Layout::Sequence),
        direction: Some(D2Direction::Right),
    })
    .apply(&mut w);
    let sequence = &w.resource::<D2SourceState>().code;
    assert!(sequence.starts_with("layout: sequence"));
    assert!(!sequence.contains("direction:") && !sequence.contains("layout: grid"));
    Undo.apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, code);
    Import(import::parse("x -> y").unwrap()).apply(&mut w);
    assert!(w.query::<&LayoutSettings>().single(&w).is_err());
    Undo.apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, code);
    Redo.apply(&mut w);
    assert!(!w.resource::<D2SourceState>().code.contains("direction:"));
}

#[test]
fn grid_rejects_either_direction_and_whole_chains_before_history() {
    let mut w = setup();
    Import(import::parse("layout: grid; a: {b: {c}; d}; x: X").unwrap()).apply(&mut w);
    let code = w.resource::<D2SourceState>().code.clone();
    for ids in [vec!["a", "b"], vec!["c", "a"], vec!["x", "b", "a", "x"]] {
        let nodes = ids
            .into_iter()
            .map(|id| ArrowNode {
                entity: shape(&mut w, id).0,
                shape_id: id.into(),
            })
            .collect();
        Connect(nodes).apply(&mut w);
        assert_eq!(w.resource::<D2SourceState>().code, code);
        assert_eq!(w.query::<&CanvasArrow>().iter(&w).count(), 0);
    }
    Undo.apply(&mut w);
    assert_eq!(w.query::<&CanvasShape>().iter(&w).count(), 0);
}

#[test]
fn grid_validation_matches_nested_scopes() {
    for edge in ["a.b -> a.b.c", "a.b -> a.d", "a -> a", "a.b.c -> x"] {
        let graph = import::parse(&format!("layout: grid; a: {{b: {{c}}; d}}; x; {edge}")).unwrap();
        assert!(graph.grid_error().is_none(), "{edge}");
    }
    for edge in ["a -> a.b", "a.b.c -> a", "a.b -> a.b.c"] {
        let graph = import::parse(&format!("a: {{layout: grid; b: {{c}}; d}}; {edge}")).unwrap();
        assert!(graph.grid_error().is_some(), "{edge}");
    }
}

#[test]
fn grid_switch_and_reparent_preserve_the_previous_document_on_conflict() {
    let mut w = setup();
    let grid = LayoutSettings {
        layout: Some(D2Layout::Grid),
        ..default()
    };
    Import(import::parse("a: {b}; a.b -> a").unwrap()).apply(&mut w);
    let before = CanvasDocument::capture(&mut w);
    Layout(grid).apply(&mut w);
    assert_eq!(CanvasDocument::capture(&mut w), before);
    let a = shape(&mut w, "a").0;
    let mut next = w.get::<CanvasShape>(a).unwrap().clone();
    let shape::ShapeKind::Basic(b) = &mut next.kind else {
        panic!()
    };
    b.layout = grid;
    PreviewShape(a, next).apply(&mut w);
    assert_eq!(CanvasDocument::capture(&mut w), before);
    assert!(!w.resource::<History>().is_previewing());
    Import(import::parse("layout: grid; a -> b").unwrap()).apply(&mut w);
    let before = CanvasDocument::capture(&mut w);
    SetParent(shape(&mut w, "b").0, Some("a".into())).apply(&mut w);
    assert_eq!(CanvasDocument::capture(&mut w), before);
    assert!(!w.resource::<History>().is_previewing());
}

#[test]
fn delete_tool_requires_a_matching_click_and_supports_undo() {
    use crate::canvas::arrow::CanvasHover;
    use bevy::window::PrimaryWindow;
    let mut w = setup();
    Import(import::parse("a -> b").unwrap()).apply(&mut w);
    let a = shape(&mut w, "a").0;
    let b = shape(&mut w, "b").0;
    let edge = w
        .query_filtered::<Entity, With<CanvasArrow>>()
        .single(&w)
        .unwrap();
    w.insert_resource(CanvasToolMode::Delete);
    let mut window = Window::default();
    window.set_cursor_position(Some(Vec2::new(100., 100.)));
    w.spawn((window, PrimaryWindow));
    let system = w.register_system(detect_shape_click);
    let click = |w: &mut World, from, to, arrow| {
        let mut buttons = ButtonInput::default();
        buttons.press(MouseButton::Left);
        for (target, release) in [(from, false), (to, true)] {
            if release {
                buttons.clear();
                buttons.release(MouseButton::Left);
            }
            w.insert_resource(buttons.clone());
            w.insert_resource(CanvasHover {
                shape: target,
                arrow,
                ..default()
            });
            w.run_system(system).unwrap();
        }
    };
    click(&mut w, Some(a), Some(b), None);
    check_arrow(&mut w, &["a", "b"]);
    click(&mut w, None, None, Some(edge));
    assert!(w.get::<CanvasArrow>(edge).is_none());
    click(&mut w, Some(a), Some(a), None);
    assert!(w.get::<CanvasShape>(a).is_none());
    assert!(w.get::<CanvasShape>(b).is_some());
    assert_eq!(*w.resource::<CanvasToolMode>(), CanvasToolMode::Delete);
    Undo.apply(&mut w);
    Undo.apply(&mut w);
    check_arrow(&mut w, &["a", "b"]);
}

#[test]
fn escape_closes_delete_picker_without_deleting_edges() {
    let mut w = setup();
    Import(import::parse("a -> b\na -> b").unwrap()).apply(&mut w);
    w.insert_resource(CanvasToolMode::Delete);
    w.init_resource::<ButtonInput<MouseButton>>();
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::Escape);
    w.insert_resource(keys);
    let panel = w
        .spawn((arrow::DeletePicker, crate::windows::BlockingModal))
        .id();
    w.add_observer(crate::canvas::on_canvas_cancel);
    w.run_system_once(crate::keyboard::dispatch_keyboard)
        .unwrap();
    assert!(w.get_entity(panel).is_err());
    assert_eq!(
        *w.resource::<CanvasToolMode>(),
        CanvasToolMode::SelectAndDrag
    );
    assert_eq!(w.query::<&CanvasArrow>().iter(&w).count(), 2);
}

#[test]
fn d2_dimensions_preserve_canvas_bounds_and_survive_history() {
    let mut w = setup();
    Import(import::parse("parent: { child: hi }").unwrap()).apply(&mut w);
    let child = shape(&mut w, "child").0;
    let parent = shape(&mut w, "parent").0;
    let original = w.get::<CanvasShape>(child).unwrap().clone();
    let parent_size = w.get::<CanvasShape>(parent).unwrap().size;
    let mut changed = original.clone();
    changed.dimensions.width = Some(320);
    PreviewShape(child, changed).apply(&mut w);
    assert!(!w.get::<CanvasShape>(child).unwrap().is_container());
    assert_eq!(w.get::<CanvasShape>(parent).unwrap().size, parent_size);
    assert_eq!(
        w.get::<Sprite>(child).unwrap().custom_size,
        Some(original.size)
    );
    assert_eq!(w.get::<CanvasShape>(child).unwrap().size, original.size);
    Save.apply(&mut w);
    Undo.apply(&mut w);
    let restored = shape(&mut w, "child").0;
    assert_eq!(w.get::<CanvasShape>(restored).unwrap(), &original);
    Redo.apply(&mut w);
    assert!(w.resource::<D2SourceState>().code.contains("width: 320"));
    let restored = shape(&mut w, "child").0;
    PreviewShape(restored, original).apply(&mut w);
    assert!(!w.resource::<D2SourceState>().code.contains("width:"));
    Cancel.apply(&mut w);
    assert!(w.resource::<D2SourceState>().code.contains("width: 320"));
}

#[test]
fn imported_vars_survive_theme_sketch_and_engine_changes() {
    let mut w = setup();
    let source = r#"vars: {
  d2-config: {theme-id: 3; sketch: true; layout-engine: elk; pad: 20}
  accent: "blue"
}
a -> b"#;
    Import(import::parse(source).unwrap()).apply(&mut w);
    Theme(4).apply(&mut w);
    let code = &w.resource::<D2SourceState>().code;
    for item in [
        "theme: 4",
        "sketch: true",
        "layout-engine: elk",
        "pad: 20",
        "accent: \"blue\"",
    ] {
        assert!(code.contains(item), "{code}");
    }
    assert!(!code.contains("theme-id:"), "{code}");
    ToggleSketch.apply(&mut w);
    Engine(Some(D2LayoutEngine::Dagre)).apply(&mut w);
    let code = &w.resource::<D2SourceState>().code;
    assert!(!code.contains("sketch:"));
    assert!(code.contains("theme: 4"));
    assert!(code.contains("layout-engine: dagre"));
    Theme(0).apply(&mut w);
    let code = &w.resource::<D2SourceState>().code;
    assert!(!code.contains("theme:") && !code.contains("theme-id:"));
    assert!(code.contains("pad: 20"));
    Import(import::parse("x -> y").unwrap()).apply(&mut w);
    assert!(!w.resource::<D2SourceState>().code.contains("vars:"));
    Undo.apply(&mut w);
    assert!(w.resource::<D2SourceState>().code.contains("pad: 20"));
}

#[test]
fn default_engine_removes_only_the_explicit_layout_engine() {
    let mut w = setup();
    Engine(Some(D2LayoutEngine::Dagre)).apply(&mut w);
    Engine(None).apply(&mut w);
    assert!(!w.resource::<D2SourceState>().code.contains("vars:"));
    assert!(w.query::<&CanvasVars>().iter(&w).next().is_none());

    Theme(3).apply(&mut w);
    ToggleSketch.apply(&mut w);
    let original = w.resource::<D2SourceState>().code.clone();
    Engine(Some(D2LayoutEngine::Elk)).apply(&mut w);
    Engine(None).apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, original);
    Undo.apply(&mut w);
    assert!(
        w.resource::<D2SourceState>()
            .code
            .contains("layout-engine: elk")
    );
    Redo.apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, original);
}

#[test]
fn variable_history_and_reference_guard() {
    use vars::VariableEdit::*;
    let mut w = setup();
    w.resource_mut::<D2SourceState>().code = "# keep\na -> b: \"${server}\"".into();
    Variable(Add(D2Var::new("server", "API"))).apply(&mut w);
    let code = w.resource::<D2SourceState>().code.clone();
    assert!(code.contains("server: API"));
    Variable(Remove("server".into())).apply(&mut w);
    Variable(Replace("server".into(), D2Var::new("other", "API"))).apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, code);
    Variable(Replace("server".into(), D2Var::new("server", "DB"))).apply(&mut w);
    assert!(w.resource::<D2SourceState>().code.contains("server: DB"));
    Undo.apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, code);
    Undo.apply(&mut w);
    assert_eq!(
        w.resource::<D2SourceState>().code,
        "# keep\na -> b: \"${server}\""
    );
}

#[test]
fn board_history_and_navigation() {
    use boards::{Boards, Edit::*, Kind::*};
    let mut w = setup();
    Import(import::parse("a: A").unwrap()).apply(&mut w);
    let base = w.resource::<D2SourceState>().code.clone();
    Board(Add(Steps, "Login".into())).apply(&mut w);
    AddShape {
        shape: CanvasShape::new("b".into(), "B".into(), default()),
        position: Vec2::X,
    }
    .apply(&mut w);
    Board(Add(Steps, "Check".into())).apply(&mut w);
    assert_eq!(w.query::<&CanvasShape>().iter(&w).count(), 2);
    let code = w.resource::<D2SourceState>().code.clone();
    assert_eq!(Boards::parse(&code).unwrap().source(), code);
    Board(Convert(Scenarios)).apply(&mut w);
    assert_eq!(w.query::<&CanvasShape>().iter(&w).count(), 1);
    Board(Convert(Layers)).apply(&mut w);
    assert_eq!(w.query::<&CanvasShape>().iter(&w).count(), 0);
    Board(Select(1)).apply(&mut w);
    assert_eq!(w.query::<&CanvasShape>().single(&w).unwrap().id, "b");
    Board(Clear).apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, base);
    Undo.apply(&mut w);
    assert_eq!(w.resource::<Boards>().active, 1);
    assert_eq!(w.resource::<Boards>().kind, Some(Layers));
    Redo.apply(&mut w);
    assert_eq!(w.resource::<Boards>().kind, None);
    Undo.apply(&mut w);
    Undo.apply(&mut w);
    assert_eq!(w.resource::<Boards>().kind, Some(Scenarios));
    Undo.apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, code);
}

#[test]
fn boards_keep_local_arrows_and_restore_after_import() {
    use boards::{Boards, Edit::*, Kind::*};
    let mut w = setup();
    Import(import::parse("a: A\nb: B").unwrap()).apply(&mut w);
    Board(Add(Steps, "First".into())).apply(&mut w);
    let nodes = ["a", "b"].map(|id| ArrowNode {
        entity: shape(&mut w, id).0,
        shape_id: id.into(),
    });
    Connect(nodes.to_vec()).apply(&mut w);
    Board(Add(Steps, "Second".into())).apply(&mut w);
    AddShape {
        shape: CanvasShape::new("c".into(), "C".into(), default()),
        position: Vec2::ZERO,
    }
    .apply(&mut w);
    let source = w.resource::<D2SourceState>().code.clone();
    assert_eq!(source.matches("a -> b").count(), 1);
    assert_eq!(source.matches("a: ").count(), 1);
    let mut w = setup();
    Import(import::parse(&source).unwrap()).apply(&mut w);
    Board(Select(2)).apply(&mut w);
    check_arrow(&mut w, &["a", "b"]);
    Board(Rename("驗證".into())).apply(&mut w);
    Board(Reorder(1)).apply(&mut w);
    assert_eq!(w.query::<&CanvasArrow>().iter(&w).count(), 0);
    Board(Duplicate("Copy".into())).apply(&mut w);
    assert_eq!(w.resource::<Boards>().pages.len(), 3);
    for _ in 0..3 {
        Board(Remove).apply(&mut w);
        if w.resource::<Boards>().kind.is_some() {
            Board(Select(1)).apply(&mut w);
        }
    }
    assert_eq!(w.resource::<Boards>().kind, None);
}

#[test]
fn board_source_edits_are_not_overwritten() {
    use boards::{Boards, Edit::*, Kind::*};
    let mut w = setup();
    let base = "# Comment\na: A\n";
    w.resource_mut::<D2SourceState>().code = base.into();
    Board(Add(Steps, "One".into())).apply(&mut w);
    let mut code = w.resource::<D2SourceState>().code.clone();
    assert_eq!(Boards::parse(&code).unwrap().base_code(), base);
    code.push_str("\n# user edit");
    w.resource_mut::<D2SourceState>().code = code.clone();
    Board(Clear).apply(&mut w);
    Theme(5).apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, code);
}

#[test]
fn inherited_deletion_does_not_desync_the_canvas() {
    use boards::{Edit::*, Kind::*};
    for kind in [Steps, Scenarios] {
        let mut w = setup();
        Import(import::parse("a -> b").unwrap()).apply(&mut w);
        Board(Add(kind, "One".into())).apply(&mut w);
        let a = shape(&mut w, "a").0;
        let arrow = w
            .query_filtered::<Entity, With<CanvasArrow>>()
            .single(&w)
            .unwrap();
        DeleteArrow(arrow).apply(&mut w);
        DeleteShape(a).apply(&mut w);
        check_arrow(&mut w, &["a", "b"]);
        Undo.apply(&mut w);
        assert_eq!(w.resource::<boards::Boards>().kind, None);
    }
}

#[test]
fn boards_share_positions_but_only_the_owner_can_move_shapes() {
    use boards::{Edit::*, Kind::*};
    let mut w = setup();
    Import(import::parse("a: A").unwrap()).apply(&mut w);
    Board(Add(Steps, "First".into())).apply(&mut w);
    let from = Vec2::new(90., 30.);
    let to = Vec2::new(250., -120.);
    AddShape {
        shape: CanvasShape::new("b".into(), "B".into(), default()),
        position: from,
    }
    .apply(&mut w);
    Board(Add(Steps, "Second".into())).apply(&mut w);
    let source = w.resource::<D2SourceState>().code.clone();
    Move {
        id: "b".into(),
        from,
        to,
    }
    .apply(&mut w);
    assert_eq!(shape(&mut w, "b").1, from);
    Board(Select(1)).apply(&mut w);
    Move {
        id: "b".into(),
        from,
        to,
    }
    .apply(&mut w);
    assert_eq!(shape(&mut w, "b").1, to);
    Undo.apply(&mut w);
    assert_eq!(shape(&mut w, "b").1, from);
    Board(Select(1)).apply(&mut w);
    assert_eq!(shape(&mut w, "b").1, from);
    Redo.apply(&mut w);
    Board(Select(2)).apply(&mut w);
    assert_eq!(shape(&mut w, "b").1, to);
    let origin = shape(&mut w, "a").1;
    Move {
        id: "a".into(),
        from: origin,
        to: Vec2::Y,
    }
    .apply(&mut w);
    Board(Select(0)).apply(&mut w);
    assert_eq!(shape(&mut w, "a").1, origin);
    Move {
        id: "a".into(),
        from: origin,
        to: Vec2::X,
    }
    .apply(&mut w);
    Board(Select(2)).apply(&mut w);
    assert_eq!(shape(&mut w, "a").1, Vec2::X);
    assert_eq!(shape(&mut w, "b").1, to);
    assert_eq!(w.resource::<D2SourceState>().code, source);

    // Scenarios also lock Base shapes while keeping Base coordinates shared.
    Board(Convert(Scenarios)).apply(&mut w);
    assert_eq!(w.query::<&CanvasShape>().iter(&w).count(), 1);
    Move {
        id: "a".into(),
        from: Vec2::X,
        to: Vec2::Y,
    }
    .apply(&mut w);
    assert_eq!(shape(&mut w, "a").1, Vec2::X);
    Board(Select(0)).apply(&mut w);
    Move {
        id: "a".into(),
        from: Vec2::X,
        to: Vec2::new(40., -20.),
    }
    .apply(&mut w);
    Board(Select(1)).apply(&mut w);
    assert_eq!(shape(&mut w, "a").1, Vec2::new(40., -20.));
    assert_eq!(shape(&mut w, "b").1, to);
}

#[test]
fn board_headers_keep_their_origin_color() {
    use boards::{Boards, Edit::*, Kind::*};
    let mut w = setup();
    Import(import::parse("a: A\nsteps: {one: {b: B}; two: {c: C}}").unwrap()).apply(&mut w);
    Board(Select(2)).apply(&mut w);
    w.run_system_once(shape::sync_board_colors).unwrap();
    let mut headers =
        w.query_filtered::<(&ChildOf, &MeshMaterial2d<ColorMaterial>), With<shape::ShapeHeader>>();
    let materials = w.resource::<Assets<ColorMaterial>>();
    assert_eq!(headers.iter(&w).count(), 3);
    for (parent, mat) in headers.iter(&w) {
        let id = &w.get::<CanvasShape>(parent.parent()).unwrap().id;
        let origin = match id.as_str() {
            "a" => 0,
            "b" => 1,
            "c" => 2,
            _ => unreachable!(),
        };
        assert_eq!(materials.get(&mat.0).unwrap().color, Boards::color(origin));
    }
    Board(Convert(Scenarios)).apply(&mut w);
    assert_eq!(w.query::<&CanvasShape>().iter(&w).count(), 2);
    assert_eq!(w.resource::<Boards>().shape_board("a"), 0);
    assert_eq!(w.resource::<Boards>().shape_board("c"), 2);
    Board(Convert(Layers)).apply(&mut w);
    assert_eq!(w.query::<&CanvasShape>().single(&w).unwrap().id, "c");
    assert_eq!(w.resource::<Boards>().shape_board("c"), 2);
    Undo.apply(&mut w);
    assert_eq!(w.resource::<Boards>().kind, Some(Scenarios));
    assert_eq!(w.resource::<Boards>().shape_board("a"), 0);
    assert_eq!(w.resource::<Boards>().shape_board("c"), 2);
}

#[test]
fn child_toolbar_updates_document_config_without_copying_it_to_boards() {
    use boards::{Boards, Edit::*, Kind::*};
    for kind in [Steps, Scenarios, Layers] {
        let mut w = setup();
        Import(import::parse("vars: {accent: blue; d2-config: {pad: 20}}\na: A").unwrap())
            .apply(&mut w);
        Board(Add(kind, "One".into())).apply(&mut w);
        Theme(3).apply(&mut w);
        ToggleSketch.apply(&mut w);
        Engine(Some(D2LayoutEngine::Elk)).apply(&mut w);
        AddShape {
            shape: CanvasShape::new("b".into(), "B".into(), default()),
            position: Vec2::ZERO,
        }
        .apply(&mut w);
        for i in [0, 1] {
            Board(Select(i)).apply(&mut w);
            let vars = w.query::<&CanvasVars>().single(&w).unwrap();
            assert_eq!(vars.get_d2_config("theme"), Some("3"));
            assert_eq!(vars.get_d2_config("sketch"), Some("true"));
            assert_eq!(vars.get_d2_config("layout-engine"), Some("elk"));
            let b = w.resource::<Boards>();
            assert_eq!(b.source().matches("d2-config:").count(), 1);
            assert!(b.base_code().contains("pad: 20"));
            assert!(b.base_code().contains("accent: blue"));
            assert!(!b.base_code().contains("b: "));
        }
        ToggleSketch.apply(&mut w);
        assert!(!w.resource::<D2SourceState>().code.contains("sketch:"));
        Undo.apply(&mut w);
        assert!(w.resource::<Boards>().base_code().contains("sketch: true"));
        Redo.apply(&mut w);
        Theme(0).apply(&mut w);
        Board(Select(0)).apply(&mut w);
        let code = &w.resource::<D2SourceState>().code;
        assert!(
            !code.contains("theme:") && !code.contains("theme-id:") && !code.contains("sketch:")
        );
        assert!(code.contains("b: "));
    }
}

#[test]
fn board_pages_dim_parents_hide_non_parents_and_lock_inherited_items() {
    use boards::{Edit::*, InheritedBoard};

    // Steps: earlier pages are dimmed & locked, current page is editable, later pages are hidden.
    let mut w = setup();
    w.init_resource::<arrow::ArrowRoutes>();
    let mut redraw = Schedule::default();
    redraw.add_systems((arrow::route_arrows, shape::sync_board_colors).chain());
    Import(import::parse("a: A\nsteps: {first: {b: B; a -> b}; second: {c: C; b -> c}}").unwrap())
        .apply(&mut w);
    let original = w.resource::<D2SourceState>().code.clone();
    for i in [0, 1, 2, 1, 0, 2] {
        Board(Select(i)).apply(&mut w);
        redraw.run(&mut w);
        assert_eq!(w.query::<&CanvasShape>().iter(&w).count(), i + 1);
        assert_eq!(w.query::<&CanvasArrow>().iter(&w).count(), i);
        assert_eq!(
            w.query_filtered::<&CanvasShape, Without<InheritedBoard>>()
                .iter(&w)
                .count(),
            1
        );
        assert_eq!(
            w.query_filtered::<&CanvasArrow, Without<InheritedBoard>>()
                .iter(&w)
                .count(),
            usize::from(i > 0)
        );
        assert_eq!(
            w.query_filtered::<&Sprite, With<ChildOf>>()
                .iter(&w)
                .count(),
            i
        );
        assert_eq!(w.resource::<D2SourceState>().code, original);
    }
    // Cannot add a shape whose ID already exists in a later step.
    Board(Select(0)).apply(&mut w);
    AddShape {
        shape: CanvasShape::new("c".into(), "Dup".into(), default()),
        position: Vec2::ZERO,
    }
    .apply(&mut w);
    assert_eq!(w.query::<&CanvasShape>().iter(&w).count(), 1);

    Board(Select(2)).apply(&mut w);
    let a = shape(&mut w, "a").0;
    let b = shape(&mut w, "b").0;
    let arrow = w
        .query_filtered::<Entity, (With<CanvasArrow>, With<InheritedBoard>)>()
        .single(&w)
        .unwrap();
    let mut changed = w.get::<CanvasShape>(a).unwrap().clone();
    changed.label = "Changed".into();
    PreviewShape(a, changed).apply(&mut w);
    DeleteShape(b).apply(&mut w);
    DeleteArrow(arrow).apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, original);
    assert!(!w.resource::<History>().is_previewing());
    Connect(vec![
        ArrowNode {
            entity: a,
            shape_id: "a".into(),
        },
        ArrowNode {
            entity: b,
            shape_id: "b".into(),
        },
    ])
    .apply(&mut w);
    assert_eq!(
        w.query_filtered::<&CanvasArrow, Without<InheritedBoard>>()
            .iter(&w)
            .count(),
        2
    );
    Undo.apply(&mut w);
    Redo.apply(&mut w);
    assert_eq!(
        w.query_filtered::<&CanvasArrow, With<InheritedBoard>>()
            .iter(&w)
            .count(),
        1
    );
    let restored = shape(&mut w, "a").0;
    assert!(w.get::<InheritedBoard>(restored).is_some());

    // Scenarios: Base is dimmed & locked on every scenario, sibling scenarios are hidden.
    let mut w = setup();
    w.init_resource::<arrow::ArrowRoutes>();
    let mut redraw = Schedule::default();
    redraw.add_systems((arrow::route_arrows, shape::sync_board_colors).chain());
    Import(
        import::parse("a: A\nscenarios: {first: {b: B; a -> b}; second: {c: C; a -> c}}").unwrap(),
    )
    .apply(&mut w);
    for (i, expected_ids, locked_count) in [
        (0, vec!["a"], 0),
        (1, vec!["a", "b"], 1),
        (2, vec!["a", "c"], 1),
    ] {
        Board(Select(i)).apply(&mut w);
        redraw.run(&mut w);
        let mut ids: Vec<_> = w
            .query::<&CanvasShape>()
            .iter(&w)
            .map(|s| s.id.as_str())
            .collect();
        ids.sort_unstable();
        assert_eq!(ids, expected_ids);
        assert_eq!(
            w.query_filtered::<&CanvasShape, With<InheritedBoard>>()
                .iter(&w)
                .count(),
            locked_count
        );
        assert_eq!(
            w.query_filtered::<&Sprite, With<ChildOf>>()
                .iter(&w)
                .count(),
            locked_count
        );
    }

    // Layers: completely independent pages, no inherited or dimmed items.
    let mut w = setup();
    w.init_resource::<arrow::ArrowRoutes>();
    let mut redraw = Schedule::default();
    redraw.add_systems((arrow::route_arrows, shape::sync_board_colors).chain());
    Import(import::parse("a: A\nlayers: {first: {b: B}; second: {c: C}}").unwrap()).apply(&mut w);
    for (i, expected_id) in [(0, "a"), (1, "b"), (2, "c")] {
        Board(Select(i)).apply(&mut w);
        redraw.run(&mut w);
        assert_eq!(
            w.query::<&CanvasShape>().single(&w).unwrap().id,
            expected_id
        );
        assert_eq!(
            w.query_filtered::<&CanvasShape, With<InheritedBoard>>()
                .iter(&w)
                .count(),
            0
        );
        assert_eq!(
            w.query_filtered::<&Sprite, With<ChildOf>>()
                .iter(&w)
                .count(),
            0
        );
    }
}

#[test]
fn identical_arrows_restore_one_occurrence_per_step() {
    let mut w = setup();
    Import(import::parse("a -> b\na -> b").unwrap()).apply(&mut w);
    let original = CanvasDocument::capture(&mut w);
    assert_eq!(original.arrows.len(), 2);
    assert_eq!(original.arrows[0], original.arrows[1]);
    for count in [1, 0] {
        let entity = w
            .query_filtered::<Entity, With<CanvasArrow>>()
            .iter(&w)
            .next()
            .unwrap();
        DeleteArrow(entity).apply(&mut w);
        assert_eq!(CanvasDocument::capture(&mut w).arrows.len(), count);
    }
    for _ in 0..3 {
        Undo.apply(&mut w);
        check_arrow(&mut w, &["a", "b"]);
        Undo.apply(&mut w);
        assert_eq!(CanvasDocument::capture(&mut w), original);
        Redo.apply(&mut w);
        check_arrow(&mut w, &["a", "b"]);
        Redo.apply(&mut w);
        assert!(CanvasDocument::capture(&mut w).arrows.is_empty());
    }
}

#[test]
fn handwritten_source_survives_cursor_changes_and_branching() {
    let mut w = setup();
    Import(import::parse("a: A").unwrap()).apply(&mut w);
    let handwritten = "# 手寫註解 🦀\na:   A\n";
    write_source(&mut w, handwritten.to_owned());
    Theme(3).apply(&mut w);
    let themed = CanvasDocument::capture(&mut w);
    Undo.apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, handwritten);
    Undo.apply(&mut w);
    Redo.apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, handwritten);
    Redo.apply(&mut w);
    assert_eq!(CanvasDocument::capture(&mut w), themed);
    Undo.apply(&mut w);
    ToggleSketch.apply(&mut w);
    assert!(!w.resource::<History>().can_redo());
    Undo.apply(&mut w);
    assert_eq!(w.resource::<D2SourceState>().code, handwritten);
}

#[test]
fn history_eviction_keeps_the_last_hundred_moves_reversible() {
    let mut w = setup();
    Import(import::parse("a: A").unwrap()).apply(&mut w);
    let (entity, origin) = shape(&mut w, "a");
    for n in 0..105 {
        Move {
            id: "a".into(),
            from: origin + Vec2::X * n as f32,
            to: origin + Vec2::X * (n + 1) as f32,
        }
        .apply(&mut w);
    }
    for _ in 0..110 {
        Undo.apply(&mut w);
    }
    assert_eq!(shape(&mut w, "a"), (entity, origin + Vec2::X * 5.));
    for _ in 0..110 {
        Redo.apply(&mut w);
    }
    assert_eq!(shape(&mut w, "a"), (entity, origin + Vec2::X * 105.));
}

#[test]
fn deleting_a_container_is_one_reversible_edit_including_parallel_connections() {
    let mut w = setup();
    Import(import::parse("outer: {left; group: {a; b; a -> b}; right}\nouter.group -> client\nouter.group -> client\nclient -> outer.group.a").unwrap()).apply(&mut w);
    let survivors =
        ["left", "right", "outer", "a", "b", "client"].map(|id| (id, shape(&mut w, id).0));
    let state = |w: &mut World| {
        let mut doc = CanvasDocument::capture(w);
        doc.shapes.sort_by(|a, b| a.shape.id.cmp(&b.shape.id));
        doc.arrows.sort_by(|a, b| a.shape_ids.cmp(&b.shape_ids));
        doc
    };
    let original = state(&mut w);
    assert_eq!(original.arrows.len(), 4);
    let group = shape(&mut w, "group").0;
    DeleteShape(group).apply(&mut w);
    let deleted = state(&mut w);
    assert_eq!(deleted.arrows.len(), 2);
    assert_eq!(
        w.get::<CanvasShape>(survivors[3].1)
            .unwrap()
            .parent_id
            .as_deref(),
        Some("outer")
    );
    for _ in 0..3 {
        Undo.apply(&mut w);
        assert_eq!(state(&mut w), original);
        for arrow in w.query::<&CanvasArrow>().iter(&w) {
            for node in &arrow.nodes {
                assert_eq!(w.get::<CanvasShape>(node.entity).unwrap().id, node.shape_id);
            }
        }
        Redo.apply(&mut w);
        assert_eq!(state(&mut w), deleted);
        for (id, entity) in survivors {
            assert_eq!(shape(&mut w, id).0, entity);
        }
    }
}

#[test]
fn shape_preview_and_history_keep_the_live_entities_on_a_board() {
    let mut w = setup();
    Import(import::parse("a: A\nlayers: {first: {b: B; c: C; b -> c}}").unwrap()).apply(&mut w);
    Board(boards::Edit::Select(1)).apply(&mut w);
    let b = shape(&mut w, "b").0;
    let c = shape(&mut w, "c").0;
    let before = CanvasDocument::capture(&mut w);
    let mut changed = w.get::<CanvasShape>(b).unwrap().clone();
    changed.label = "新名稱".into();
    PreviewShape(b, changed.clone()).apply(&mut w);
    Cancel.apply(&mut w);
    assert_eq!(CanvasDocument::capture(&mut w), before);
    PreviewShape(b, changed).apply(&mut w);
    Save.apply(&mut w);
    let after = CanvasDocument::capture(&mut w);
    assert_ne!(after.source, before.source);
    Undo.apply(&mut w);
    assert_eq!(CanvasDocument::capture(&mut w), before);
    Redo.apply(&mut w);
    assert_eq!(CanvasDocument::capture(&mut w), after);
    assert_eq!(shape(&mut w, "b").0, b);
    assert_eq!(shape(&mut w, "c").0, c);
}

#[test]
fn recoloring_one_parallel_arrow_needs_no_document_capture() {
    let mut w = setup();
    Import(import::parse("a -> b\na -> b").unwrap()).apply(&mut w);
    let captures = document_io::CAPTURES.get();
    let entity = w
        .query_filtered::<Entity, With<CanvasArrow>>()
        .iter(&w)
        .last()
        .unwrap();
    let original = w.get::<CanvasArrow>(entity).unwrap().clone();
    let mut edited = original.clone();
    edited.style.stroke = Some("#336699".into());
    PreviewArrow(entity, edited.clone()).apply(&mut w);
    Cancel.apply(&mut w);
    assert_eq!(w.get::<CanvasArrow>(entity), Some(&original));
    PreviewArrow(entity, edited.clone()).apply(&mut w);
    edited.style.stroke = Some("#ff0000".into());
    PreviewArrow(entity, edited.clone()).apply(&mut w);
    Save.apply(&mut w);
    let count = |w: &mut World, wanted: &CanvasArrow| {
        w.query::<&CanvasArrow>()
            .iter(w)
            .filter(|a| *a == wanted)
            .count()
    };
    for _ in 0..3 {
        Undo.apply(&mut w);
        assert_eq!(count(&mut w, &original), 2);
        Redo.apply(&mut w);
        assert_eq!(count(&mut w, &original), 1);
        assert_eq!(count(&mut w, &edited), 1);
    }
    let e = w
        .query::<(Entity, &CanvasArrow)>()
        .iter(&w)
        .find(|(_, a)| *a == &edited)
        .unwrap()
        .0;
    PreviewArrow(e, original.clone()).apply(&mut w);
    DeleteArrow(e).apply(&mut w);
    assert_eq!(count(&mut w, &original), 1);
    Undo.apply(&mut w);
    assert_eq!(count(&mut w, &edited), 1);
    assert_eq!(document_io::CAPTURES.get(), captures);
}

#[test]
fn arrow_history_distinguishes_local_and_inherited_duplicates() {
    use boards::{Edit::Select, InheritedBoard};
    let mut w = setup();
    Import(import::parse("a -> b\nsteps: {first: {a -> b}}").unwrap()).apply(&mut w);
    Board(Select(1)).apply(&mut w);
    let inherited = w
        .query_filtered::<Entity, (With<CanvasArrow>, With<InheritedBoard>)>()
        .single(&w)
        .unwrap();
    let local = w
        .query_filtered::<Entity, (With<CanvasArrow>, Without<InheritedBoard>)>()
        .single(&w)
        .unwrap();
    let original = w.get::<CanvasArrow>(inherited).unwrap().clone();
    let mut changed = original.clone();
    changed.label = Some("local".into());
    PreviewArrow(local, changed.clone()).apply(&mut w);
    Save.apply(&mut w);
    Undo.apply(&mut w);
    Redo.apply(&mut w);
    assert_eq!(w.get::<CanvasArrow>(inherited), Some(&original));
    assert_eq!(w.get::<CanvasArrow>(local), Some(&changed));
}

#[test]
fn settings_round_trip_without_captures_on_canvas_and_child_board() {
    for child in [false, true] {
        let mut w = setup();
        let source = if child {
            "root: A\nlayers: {first: {a -> b}}"
        } else {
            "a -> b"
        };
        Import(import::parse(source).unwrap()).apply(&mut w);
        if child {
            Board(boards::Edit::Select(1)).apply(&mut w);
        }
        let entity = shape(&mut w, "a").0;
        let state = |w: &mut World| {
            (
                w.query::<&LayoutSettings>().iter(w).next().copied(),
                w.query::<&CanvasVars>().iter(w).next().cloned(),
                w.resource::<D2SourceState>().code.clone(),
                w.resource::<boards::Boards>().clone(),
            )
        };
        let start = w.resource::<History>().cursor;
        let captures = document_io::CAPTURES.get();
        let mut states = vec![state(&mut w)];
        for action in [
            Variable(vars::VariableEdit::Add(D2Var::new("accent", "blue"))),
            Layout(LayoutSettings {
                direction: Some(D2Direction::Right),
                ..default()
            }),
            Theme(3),
            Engine(Some(D2LayoutEngine::Elk)),
            ToggleSketch,
        ] {
            action.apply(&mut w);
            assert_eq!(w.resource::<History>().cursor, start + states.len());
            states.push(state(&mut w));
        }
        for expected in states[..5].iter().rev() {
            Undo.apply(&mut w);
            assert_eq!(&state(&mut w), expected);
        }
        for expected in &states[1..] {
            Redo.apply(&mut w);
            assert_eq!(&state(&mut w), expected);
        }
        assert_eq!(shape(&mut w, "a").0, entity);
        assert_eq!(document_io::CAPTURES.get(), captures);
    }
}

#[test]
fn board_actions_and_navigation_avoid_captures_and_keep_the_index_live() {
    use boards::Edit::*;
    let mut w = setup();
    w.init_resource::<shape::ShapeIndex>();
    Import(import::parse("root: R\nlayers: {one: {a -> b}; two: {c -> d}}").unwrap()).apply(&mut w);
    let count = document_io::CAPTURES.get();
    let cursor = w.resource::<History>().cursor;
    Board(Select(1)).apply(&mut w);
    assert_eq!(w.resource::<History>().cursor, cursor);
    let a = shape::lookup(&mut w, "a").unwrap();
    assert!(shape::lookup(&mut w, "root").is_none());
    Board(Rename("renamed".into())).apply(&mut w);
    Undo.apply(&mut w);
    assert_eq!(shape::lookup(&mut w, "a"), Some(a));
    assert_eq!(w.resource::<boards::Boards>().name(1), "one");
    Redo.apply(&mut w);
    let before = w.resource::<D2SourceState>().code.clone();
    for edit in [Reorder(2), Duplicate("copy".into()), Remove, Clear] {
        Board(edit).apply(&mut w);
    }
    for _ in 0..4 {
        Undo.apply(&mut w);
    }
    assert_eq!(w.resource::<D2SourceState>().code, before);
    check_arrow(&mut w, &["a", "b"]);
    Board(Select(2)).apply(&mut w);
    assert!(shape::lookup(&mut w, "a").is_none());
    Redo.apply(&mut w);
    assert_eq!(w.resource::<boards::Boards>().name(2), "renamed");
    assert!(shape::lookup(&mut w, "a").is_some());
    Undo.apply(&mut w);
    check_arrow(&mut w, &["c", "d"]);
    assert_eq!(document_io::CAPTURES.get(), count);
}

#[test]
fn preview_source_is_batched_and_save_flushes_the_last_change() {
    let mut w = setup();
    w.init_resource::<PendingSource>();
    Import(import::parse("a: original").unwrap()).apply(&mut w);
    let a = shape::lookup(&mut w, "a").unwrap();
    let mut item = w.get::<CanvasShape>(a).unwrap().clone();
    for label in ["first", "second"] {
        item.label = label.into();
        PreviewShape(a, item.clone()).apply(&mut w);
    }
    assert!(w.resource::<D2SourceState>().code.contains("original"));
    flush_preview_source(&mut w);
    assert!(w.resource::<D2SourceState>().code.contains("second"));
    item.label = "last".into();
    PreviewShape(a, item).apply(&mut w);
    Save.apply(&mut w);
    assert!(w.resource::<D2SourceState>().code.contains("last"));
    assert!(!w.resource::<PendingSource>().0);
    Undo.apply(&mut w);
    assert!(w.resource::<D2SourceState>().code.contains("original"));
}

#[test]
fn manual_vars_survive_undo_of_the_next_toolbar_edit() {
    let mut w = setup();
    Import(import::parse("a: A").unwrap()).apply(&mut w);
    let code = "vars: {accent: blue}\na: A";
    let vars = import::source_vars(code).unwrap();
    set_component(&mut w, Some(vars.clone()));
    write_source(&mut w, code.into());
    Theme(3).apply(&mut w);
    Undo.apply(&mut w);
    assert_eq!(w.query::<&CanvasVars>().single(&w).unwrap(), &vars);
    assert_eq!(w.resource::<D2SourceState>().code, code);
    Undo.apply(&mut w);
    assert!(w.query::<&CanvasVars>().iter(&w).next().is_none());
    Redo.apply(&mut w);
    assert_eq!(w.query::<&CanvasVars>().single(&w).unwrap(), &vars);
}
