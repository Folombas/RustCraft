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
                (
                    player_movement,
                    flip_visual,
                    update_rabbit_pose,
                    animate_rabbit,
                )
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

const RABBIT_FRAME_SIZE: UVec2 = UVec2::new(32, 26);
const RABBIT_RUN_FRAMES: usize = 6;
const RABBIT_IDLE_FRAMES: usize = 10;

/// Корневой узел визуала: его scale.x разворачивает зайца по direction.
#[derive(Component)]
struct PlayerVisual;

#[derive(Component)]
struct RabbitIdle;

#[derive(Component)]
struct RabbitRun;

/// Таймер и число кадров для одного из двух sprite-листов зайца.
#[derive(Component)]
struct RabbitAnimation {
    timer: Timer,
    frame_count: usize,
}

impl RabbitAnimation {
    fn new(frame_count: usize, frame_duration: f32) -> Self {
        Self {
            timer: Timer::from_seconds(frame_duration, TimerMode::Repeating),
            frame_count,
        }
    }
}

fn spawn_player(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
    config: Res<WorldConfig>,
) {
    // Исходные листы состоят из кадров 32×26: run — 6 кадров, idle — 10.
    let run_layout = atlas_layouts.add(TextureAtlasLayout::from_grid(
        RABBIT_FRAME_SIZE,
        RABBIT_RUN_FRAMES as u32,
        1,
        None,
        None,
    ));
    let idle_layout = atlas_layouts.add(TextureAtlasLayout::from_grid(
        RABBIT_FRAME_SIZE,
        RABBIT_IDLE_FRAMES as u32,
        1,
        None,
        None,
    ));
    let run_image = asset_server.load("player/rabbit_run.png");
    let idle_image = asset_server.load("player/rabbit_idle.png");

    let player_entity = commands
        .spawn((
            Player {
                speed: 250.0,
                jump_force: 480.0,
                facing: 1.0,
            },
            ShadowTarget,
            RigidBody::Dynamic,
            // Прямоугольник лучше соответствует телу и лапам зайца, чем круг Pac-Man.
            Collider::rectangle(42.0, 44.0),
            // Немного меньший cast shape не задевает собственный collider.
            ShapeCaster::new(
                Collider::rectangle(40.0, 42.0),
                RVec2::ZERO,
                0.0,
                Dir2::NEG_Y,
            )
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
            parent
                .spawn((
                    PlayerVisual,
                    Transform::default(),
                    Visibility::default(),
                    InheritedVisibility::default(),
                    ViewVisibility::default(),
                ))
                .with_children(|visual| {
                    visual.spawn((
                        RabbitIdle,
                        Sprite::from_atlas_image(
                            idle_image,
                            TextureAtlas {
                                layout: idle_layout,
                                index: 0,
                            },
                        ),
                        // Небольшой offset ставит лапы на уровень collider.
                        Transform::from_xyz(0.0, 3.0, 0.0).with_scale(Vec3::splat(2.0)),
                        RabbitAnimation::new(RABBIT_IDLE_FRAMES, 1.0 / 5.0),
                        Visibility::default(),
                        InheritedVisibility::default(),
                        ViewVisibility::default(),
                    ));
                    visual.spawn((
                        RabbitRun,
                        Sprite::from_atlas_image(
                            run_image,
                            TextureAtlas {
                                layout: run_layout,
                                index: 0,
                            },
                        ),
                        Transform::from_xyz(0.0, 3.0, 0.1).with_scale(Vec3::splat(2.0)),
                        RabbitAnimation::new(RABBIT_RUN_FRAMES, 1.0 / 12.0),
                        Visibility::Hidden,
                        InheritedVisibility::default(),
                        ViewVisibility::default(),
                    ));
                });
        })
        .id();

    spawn_shadow(
        &mut commands,
        &asset_server,
        player_entity,
        Vec2::new(44.0, 12.0),
        config.ground_y(),
    );
}

pub(crate) fn cleanup_player(mut commands: Commands, query: Query<Entity, With<Player>>) {
    for entity in &query {
        // Дочерние sprite-листы удаляются вместе с корнем игрока.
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

/// Разворачиваем только визуал, не меняя физический collider.
fn flip_visual(
    player_query: Query<&Player, (With<Player>, Without<PlayerVisual>)>,
    mut visual_query: Query<&mut Transform, (With<PlayerVisual>, Without<Player>)>,
) {
    for player in &player_query {
        for mut transform in &mut visual_query {
            // Исходные кадры смотрят влево, поэтому разворот инвертирован.
            transform.scale.x = if player.facing >= 0.0 { -1.0 } else { 1.0 };
        }
    }
}

/// Показываем run во время движения и idle в покое.
#[allow(clippy::type_complexity)] // Фильтры нужны для disjoint access к visibility.
fn update_rabbit_pose(
    player_query: Query<&LinearVelocity, (With<Player>, Without<RabbitIdle>, Without<RabbitRun>)>,
    mut idle_query: Query<&mut Visibility, (With<RabbitIdle>, Without<Player>, Without<RabbitRun>)>,
    mut run_query: Query<&mut Visibility, (With<RabbitRun>, Without<Player>, Without<RabbitIdle>)>,
) {
    let moving = player_query
        .single()
        .map(|velocity| velocity.x.abs() > 1.0)
        .unwrap_or(false);

    for mut visibility in &mut idle_query {
        *visibility = if moving {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
    }
    for mut visibility in &mut run_query {
        *visibility = if moving {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

pub(crate) fn next_animation_frame(current: usize, frame_count: usize) -> usize {
    (current + 1) % frame_count
}

/// Переключаем кадры atlas; ноги и руки двигаются за счёт исходных кадров спрайт-листа.
fn animate_rabbit(time: Res<Time>, mut query: Query<(&mut RabbitAnimation, &mut Sprite)>) {
    for (mut animation, mut sprite) in &mut query {
        animation.timer.tick(time.delta());
        if animation.timer.just_finished()
            && let Some(atlas) = sprite.texture_atlas.as_mut()
        {
            atlas.index = next_animation_frame(atlas.index, animation.frame_count);
        }
    }
}
