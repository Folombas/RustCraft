use crate::config::WorldConfig;
use crate::menu::GameState;
use avian2d::prelude::*;
use bevy::prelude::*;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Playing), spawn_player)
            .add_systems(
                Update,
                (player_movement, animate_pacman, flip_visual).run_if(in_state(GameState::Playing)),
            );
    }
}

#[derive(Component)]
pub struct Player {
    pub speed: f32,
    pub jump_force: f32,
    pub facing: f32,
}

/// Корневой узел визуала (чтобы разворачивать Pac-Man по X)
#[derive(Component)]
struct PlayerVisual;

/// Рот-треугольник (для анимации «чавканья»)
#[derive(Component)]
struct PacMouth;

fn spawn_player(
    mut commands: Commands,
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

    commands
        .spawn((
            Player {
                speed: 250.0,
                jump_force: 480.0,
                facing: 1.0,
            },
            RigidBody::Dynamic,
            Collider::circle(16.0),
            LockedAxes::ROTATION_LOCKED,
            Transform::from_xyz(config.player_spawn.x, config.player_spawn.y, 1.0),
        ))
        .with_children(|parent| {
            // Визуальная обёртка: её scale.x отвечает за направление взгляда
            parent
                .spawn((PlayerVisual, Transform::default()))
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
        });
}

fn player_movement(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut query: Query<(&mut Player, &mut LinearVelocity)>,
) {
    for (mut player, mut velocity) in query.iter_mut() {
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

        // Прыжок: стрелка вверх или пробел, если стоим на поверхности/платформе
        let grounded = velocity.y.abs() < 130.0;
        if grounded
            && (keyboard_input.just_pressed(KeyCode::ArrowUp)
                || keyboard_input.just_pressed(KeyCode::Space))
        {
            velocity.y = player.jump_force;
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
