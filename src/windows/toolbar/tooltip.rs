use bevy::prelude::*;
use bevy::text::FontSize;

use crate::ui::UiRootEntity;

#[derive(Component)]
pub struct ToolButtonTooltip {
    pub text: &'static str,
    pub hovered: bool,
    pub timer: f32,
}

#[derive(Component)]
pub struct GlobalTooltipBubble;

#[derive(Component)]
pub struct GlobalTooltipText;

pub fn init_global_tooltip(mut commands: Commands, ui_root: Res<UiRootEntity>) {
    commands.entity(ui_root.0).with_children(|root| {
        root.spawn((
            GlobalTooltipBubble,
            Visibility::Hidden,
            ZIndex(500),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.2)),
            BackgroundColor(Color::srgb(0.08, 0.09, 0.11)),
            Pickable::IGNORE,
        ))
        .with_children(|tip| {
            tip.spawn((
                GlobalTooltipText,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(Color::srgb(0.92, 0.94, 0.98)),
                Pickable::IGNORE,
            ));
        });
    });
}

pub fn hide_global_tooltip(tip_q: &mut Query<&mut Visibility, With<GlobalTooltipBubble>>) {
    if let Ok(mut vis) = tip_q.single_mut() {
        *vis = Visibility::Hidden;
    }
}

pub fn update_global_tooltip(
    time: Res<Time>,
    mut btn_q: Query<(&mut ToolButtonTooltip, &UiGlobalTransform, &ComputedNode)>,
    mut tip_q: Query<(&mut Visibility, &mut Node), With<GlobalTooltipBubble>>,
    mut text_q: Query<&mut Text, With<GlobalTooltipText>>,
) {
    const DELAY: f32 = 0.4;

    for (mut tooltip, transform, computed) in &mut btn_q {
        if !tooltip.hovered {
            continue;
        }
        tooltip.timer += time.delta_secs();
        if tooltip.timer >= DELAY {
            if let Ok((mut vis, mut node)) = tip_q.single_mut() {
                let inv_scale = computed.inverse_scale_factor();
                let center = transform.translation * inv_scale;
                let half_size = computed.size() * inv_scale * 0.5;

                node.left = Val::Px((center.x - half_size.x - 14.0).max(0.0));
                node.top = Val::Px(center.y + half_size.y - 14.0 + 6.0);
                *vis = Visibility::Inherited;
            }
            if let Ok(mut text) = text_q.single_mut() {
                if text.0 != tooltip.text {
                    text.0 = tooltip.text.to_string();
                }
            }
        }
    }
}
