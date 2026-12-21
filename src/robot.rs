use bevy::prelude::*;

use crate::animation::SpriteAnimation;
use crate::config::WorldConfig;
use crate::layers;
use crate::menu::GameState;
use crate::player::Player;

pub struct RobotPlugin;

impl Plugin for RobotPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Playing), spawn_robot)
            .add_systems(OnEnter(GameState::Playing), spawn_robot_hud)
            .add_systems(OnExit(GameState::Playing), cleanup_robot)
            .add_systems(Update, follow_robot.run_if(in_state(GameState::Playing)));
    }
}

#[derive(Component)]
pub struct RobotCompanion;

#[derive(Component)]
struct RobotHudRoot;

fn spawn_robot(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
    config: Res<WorldConfig>,
) {
    let layout = atlas_layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(48, 48),
        2,
        1,
        None,
        None,
    ));
    commands.spawn((
        RobotCompanion,
        Sprite::from_atlas_image(
            asset_server.load("robot/drone.png"),
            TextureAtlas { layout, index: 0 },
        ),
        SpriteAnimation::new(2, 0.12),
        Transform::from_xyz(
            config.player_spawn.x + 80.0,
            config.player_spawn.y + 100.0,
            layers::ROBOT,
        )
        .with_scale(Vec3::splat(1.9)),
        Visibility::default(),
        InheritedVisibility::default(),
        ViewVisibility::default(),
    ));
}

/// Робот не использует физику: плавно следует за героем и покачивается в воздухе.
#[allow(clippy::type_complexity)] // Фильтры обеспечивают disjoint access к Transform.
fn follow_robot(
    time: Res<Time>,
    player_query: Query<(&Player, &GlobalTransform), (With<Player>, Without<RobotCompanion>)>,
    mut robot_query: Query<&mut Transform, (With<RobotCompanion>, Without<Player>)>,
) {
    let Ok((player, player_transform)) = player_query.single() else {
        return;
    };
    let player_position = player_transform.translation().truncate();
    let bob = (time.elapsed_secs() * 2.2).sin() * 8.0;
    let target = player_position + Vec2::new(-player.facing * 85.0, 110.0 + bob);

    for mut transform in &mut robot_query {
        let blend = (1.0 - (-3.0 * time.delta_secs()).exp()).clamp(0.0, 1.0);
        let target_transform = Vec3::new(target.x, target.y, layers::ROBOT);
        transform.translation = transform.translation.lerp(target_transform, blend);
    }
}

fn spawn_robot_hud(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(24.0),
                bottom: Val::Px(24.0),
                ..default()
            },
            RobotHudRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Text::new("Робот-помощник: на связи"),
                TextFont {
                    font: asset_server.load("fonts/LiberationSans-Regular.ttf").into(),
                    font_size: FontSize::Px(20.0),
                    ..default()
                },
                TextColor(Color::srgb(0.75, 0.9, 1.0)),
            ));
        });
}

#[allow(clippy::type_complexity)] // Cleanup объединяет робота и его HUD.
fn cleanup_robot(
    mut commands: Commands,
    roots: Query<Entity, Or<(With<RobotCompanion>, With<RobotHudRoot>)>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}
