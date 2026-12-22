use crate::canvas::shape::{BASIC_KINDS, kind_label};
use crate::ui::dropdown::spawn_dropdown_option;
use bevy::{prelude::*, text::FontSize};

fn groups(container: bool) -> Vec<(&'static str, Vec<&'static str>)> {
    let mut groups = Vec::new();
    if !container {
        groups.push(("Text & Code", vec!["text"]));
        groups.push(("UML & SQL", vec!["class", "sql-table"]));
    }
    groups.push(("Images", vec!["image"]));
    groups.push((
        "Basic shapes",
        BASIC_KINDS
            .iter()
            .copied()
            .filter(|k| *k != "image")
            .collect(),
    ));
    groups
}

// Headers are not options. Both editors pass the D2 key through unchanged.
pub(super) fn spawn_shape_options(
    menu: &mut ChildSpawnerCommands,
    container: bool,
    select: fn(&mut Commands, &'static str),
) {
    for (title, keys) in groups(container) {
        menu.spawn((
            Node {
                flex_shrink: 0.,
                padding: UiRect::axes(Val::Px(8.), Val::Px(4.)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.23, 0.55, 0.94, 0.13)),
            Text::new(title),
            TextFont {
                font_size: FontSize::Px(12.),
                ..default()
            },
            TextColor(Color::srgb(0.54, 0.77, 1.)),
            Pickable::IGNORE,
        ));
        for key in keys {
            spawn_dropdown_option(menu, kind_label(key), move |cmds| select(cmds, key));
        }
    }
}

#[test]
fn shape_groups_keep_options_unique_and_filter_containers() {
    use crate::canvas::shape::ShapeKind;
    for container in [true, false] {
        let mut keys = std::collections::HashSet::new();
        for (_, group) in groups(container) {
            assert!(!group.is_empty());
            for key in group {
                assert!(keys.insert(key));
                assert!(!container || matches!(ShapeKind::from_d2(key), ShapeKind::Basic(_)));
            }
        }
        assert!(BASIC_KINDS.iter().all(|key| keys.contains(key)));
        for key in ["text", "class", "sql-table"] {
            assert_eq!(keys.contains(key), !container);
        }
    }
}
