use crate::config::WorldConfig;
use crate::layers;
use crate::menu::GameState;
use crate::shadows::{ShadowTarget, spawn_shadow};
use avian2d::math::RVec2;
use avian2d::prelude::*;
use bevy::prelude::*;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Playing), spawn_player)
            .add_systems(OnExit(GameState::Playing), cleanup_player)
            .add_systems(
                Update,
                (player_movement, flip_visual, animate_pacman)
                    .chain()
                    .run_if(in_state(GameState::Playing)),
            );
    }
}

#[derive(Component)]
pub struct Player {
    pub speed: f32,
    pub jump_force: f32,
    pub facing: f32,
}

/// Маркер реального контакта с опорой, полученного через ShapeCaster.
#[derive(Component)]
#[component(storage = "SparseSet")]
struct Grounded;

/// Время, в течение которого можно прыгнуть после схода с платформы.
#[derive(Component)]
struct CoyoteTime(f32);

/// Буфер нажатия прыжка для обработки ввода незадолго до приземления.
#[derive(Component)]
struct JumpBuffer(f32);

const COYOTE_DURATION: f32 = 0.12;
const JUMP_BUFFER_DURATION: f32 = 0.12;
const GROUND_NORMAL_LIMIT: f32 = -0.5;

/// Корневой узел визуала (чтобы разворачивать Pac-Man по X)
#[derive(Component)]
struct PlayerVisual;

/// Рот-треугольник (для анимации «чавканья»)
#[derive(Component)]
struct PacMouth;

fn spawn_player(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    config: Res<WorldConfig>,
) {
    let yellow = materials.add(Color::srgb(1.0, 0.85, 0.0));
    let dark = materials.add(Color::srgb(0.08, 0.09, 0.14));
    let white = materials.add(Color::WHITE);
    let black = materials.add(Color::BLACK);

    let body_mesh = meshes.add(Circle::new(16.0));
    let mouth_mesh = meshes.add(Triangle2d::new(
        Vec2::new(0.0, 0.0),
        Vec2::new(16.0, -10.0),
        Vec2::new(16.0, 10.0),
    ));
    let eye_white_mesh = meshes.add(Circle::new(4.5));
    let pupil_mesh = meshes.add(Circle::new(2.2));

    let player_entity = commands
        .spawn((
            Player {
                speed: 250.0,
                jump_force: 480.0,
                facing: 1.0,
            },
            ShadowTarget,
            RigidBody::Dynamic,
            Collider::circle(16.0),
            // Немного меньший cast shape не задевает собственный collider.
            ShapeCaster::new(Collider::circle(15.5), RVec2::ZERO, 0.0, Dir2::NEG_Y)
                .with_max_distance(6.0)
                .with_target_distance(1.0),
            CoyoteTime(0.0),
            JumpBuffer(0.0),
            LockedAxes::ROTATION_LOCKED,
            Transform::from_xyz(config.player_spawn.x, config.player_spawn.y, layers::PLAYER),
            Visibility::default(),
            InheritedVisibility::default(),
            ViewVisibility::default(),
        ))
        .with_children(|parent| {
            // Визуальная обёртка: её scale.x отвечает за направление взгляда
            parent
                .spawn((
                    PlayerVisual,
                    Transform::default(),
                    Visibility::default(),
                    InheritedVisibility::default(),
                    ViewVisibility::default(),
                ))
                .with_children(|visual| {
                    // Жёлтое тело-круг
                    visual.spawn((
                        Mesh2d(body_mesh),
                        MeshMaterial2d(yellow),
                        Transform::from_xyz(0.0, 0.0, 0.0),
                    ));
                    // Тёмный рот (выглядит как вырез в круге)
                    visual.spawn((
                        PacMouth,
                        Mesh2d(mouth_mesh),
                        MeshMaterial2d(dark),
                        Transform::from_xyz(0.0, 0.0, 0.1),
                    ));
                    // Левый глаз
                    visual.spawn((
                        Mesh2d(eye_white_mesh.clone()),
                        MeshMaterial2d(white.clone()),
                        Transform::from_xyz(-3.0, 8.0, 0.2),
                    ));
                    visual.spawn((
                        Mesh2d(pupil_mesh.clone()),
                        MeshMaterial2d(black.clone()),
                        Transform::from_xyz(-1.5, 8.3, 0.3),
                    ));
                    // Правый глаз
                    visual.spawn((
                        Mesh2d(eye_white_mesh),
                        MeshMaterial2d(white),
                        Transform::from_xyz(6.0, 7.0, 0.2),
                    ));
                    visual.spawn((
                        Mesh2d(pupil_mesh),
                        MeshMaterial2d(black),
                        Transform::from_xyz(7.5, 7.3, 0.3),
                    ));
                });
        })
        .id();

    spawn_shadow(
        &mut commands,
        &asset_server,
        player_entity,
        Vec2::new(30.0, 10.0),
        config.ground_y(),
    );
}

pub(crate) fn cleanup_player(mut commands: Commands, query: Query<Entity, With<Player>>) {
    for entity in &query {
        // Дочерние сущности визуала удаляются вместе с корнем игрока.
        commands.entity(entity).despawn();
    }
}

pub(crate) fn has_ground_contact(hits: &ShapeHits) -> bool {
    hits.iter().any(|hit| hit.normal2.y < GROUND_NORMAL_LIMIT)
}

#[allow(clippy::type_complexity)] // Query намеренно включает все компоненты состояния игрока.
fn player_movement(
    mut commands: Commands,
    time: Res<Time>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut query: Query<(
        Entity,
        &mut Player,
        &mut LinearVelocity,
        &ShapeHits,
        Option<&Grounded>,
        &mut CoyoteTime,
        &mut JumpBuffer,
    )>,
) {
    let delta = time.delta_secs();

    for (entity, mut player, mut velocity, hits, grounded, mut coyote, mut jump_buffer) in
        &mut query
    {
        let mut direction = 0.0;
        if keyboard_input.pressed(KeyCode::ArrowLeft) {
            direction -= 1.0;
        }
        if keyboard_input.pressed(KeyCode::ArrowRight) {
            direction += 1.0;
        }
        velocity.x = direction * player.speed;

        if direction != 0.0 {
            player.facing = direction;
        }

        // ShapeCaster даёт нормаль нижней части cast shape: у опоры она направлена вниз.
        let is_grounded = has_ground_contact(hits);
        let was_grounded = grounded.is_some();

        // Не восстановляем coyote time во время подъёма после собственного прыжка.
        if is_grounded && velocity.y <= 0.0 {
            if !was_grounded {
                commands.entity(entity).insert(Grounded);
            }
            coyote.0 = COYOTE_DURATION;
        } else {
            if was_grounded {
                commands.entity(entity).remove::<Grounded>();
            }
            coyote.0 = (coyote.0 - delta).max(0.0);
        }

        if keyboard_input.just_pressed(KeyCode::ArrowUp)
            || keyboard_input.just_pressed(KeyCode::Space)
        {
            jump_buffer.0 = JUMP_BUFFER_DURATION;
        } else {
            jump_buffer.0 = (jump_buffer.0 - delta).max(0.0);
        }

        if jump_buffer.0 > 0.0 && coyote.0 > 0.0 && velocity.y <= 0.0 {
            velocity.y = player.jump_force;
            jump_buffer.0 = 0.0;
            coyote.0 = 0.0;
            if was_grounded {
                commands.entity(entity).remove::<Grounded>();
            }
        }
    }
}

/// Разворачиваем визуал Pac-Man по направлению движения
fn flip_visual(query: Query<&Player>, mut visual_query: Query<&mut Transform, With<PlayerVisual>>) {
    for player in &query {
        for mut transform in &mut visual_query {
            transform.scale.x = if player.facing >= 0.0 { 1.0 } else { -1.0 };
        }
    }
}

/// Анимация открывания/закрывания рта Pac-Man
fn animate_pacman(time: Res<Time>, mut query: Query<&mut Transform, With<PacMouth>>) {
    let chomp = (time.elapsed_secs() * 12.0).sin().abs() * 0.7 + 0.3;
    for mut transform in &mut query {
        transform.scale.y = chomp;
    }
}
