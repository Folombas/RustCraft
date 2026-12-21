use crate::animation::SpriteAnimation;
use crate::audio::{AudioSettings, GameAudio, GameSound, play_game_sound};
use crate::config::WorldConfig;
use crate::energy::{Buff, Energy, EnergyConfig};
use crate::layers;
use crate::menu::GameState;
use crate::movement::{Mover, Riding};
use crate::progression::Experience;
use crate::season::Season;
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
                (player_movement, flip_visual, update_human_pose)
                    .chain()
                    .run_if(crate::menu::gameplay_active),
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
pub(crate) struct Grounded;

/// Время, в течение которого можно прыгнуть после схода с платформы.
#[derive(Component)]
pub(crate) struct CoyoteTime(pub f32);

/// Буфер нажатия прыжка для обработки ввода незадолго до приземления.
#[derive(Component)]
pub(crate) struct JumpBuffer(pub f32);

const COYOTE_DURATION: f32 = 0.12;
const JUMP_BUFFER_DURATION: f32 = 0.12;
const GROUND_NORMAL_LIMIT: f32 = -0.5;

const HUMAN_FRAME_SIZE: UVec2 = UVec2::new(96, 128);
const HUMAN_IDLE_FRAMES: usize = 2;
const HUMAN_RUN_FRAMES: usize = 8;

/// Корневой узел визуала: его scale.x разворачивает героя по направлению.
#[derive(Component)]
struct PlayerVisual;

#[derive(Component)]
struct HumanIdle;

#[derive(Component)]
struct HumanRun;

#[derive(Component)]
struct HumanJump;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HumanPose {
    Idle,
    Run,
    Jump,
}

fn spawn_player(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
    config: Res<WorldConfig>,
) {
    let idle_layout = atlas_layouts.add(TextureAtlasLayout::from_grid(
        HUMAN_FRAME_SIZE,
        HUMAN_IDLE_FRAMES as u32,
        1,
        None,
        None,
    ));
    let run_layout = atlas_layouts.add(TextureAtlasLayout::from_grid(
        HUMAN_FRAME_SIZE,
        HUMAN_RUN_FRAMES as u32,
        1,
        None,
        None,
    ));
    let idle_image = asset_server.load("human/human_idle.png");
    let run_image = asset_server.load("human/human_run.png");
    let jump_image = asset_server.load("human/human_jump.png");

    let player_entity = commands
        .spawn((
            Player {
                speed: 250.0,
                jump_force: 480.0,
                facing: 1.0,
            },
            Mover::default(),
            Energy::default(),
            Buff::default(),
            ShadowTarget,
            RigidBody::Dynamic,
            // Человек выше зайки: collider соответствует телу и ногам.
            Collider::rectangle(52.0, 92.0),
            ShapeCaster::new(
                Collider::rectangle(50.0, 90.0),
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
        .insert(Experience::default())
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
                        HumanIdle,
                        Sprite::from_atlas_image(
                            idle_image,
                            TextureAtlas {
                                layout: idle_layout,
                                index: 0,
                            },
                        ),
                        // Прозрачный верх кадра компенсирован offset, ноги стоят на collider.
                        Transform::from_xyz(0.0, 18.0, 0.0).with_scale(Vec3::splat(1.0)),
                        SpriteAnimation::new(HUMAN_IDLE_FRAMES, 0.5),
                        Visibility::default(),
                        InheritedVisibility::default(),
                        ViewVisibility::default(),
                    ));
                    visual.spawn((
                        HumanRun,
                        Sprite::from_atlas_image(
                            run_image,
                            TextureAtlas {
                                layout: run_layout,
                                index: 0,
                            },
                        ),
                        Transform::from_xyz(0.0, 18.0, 0.1).with_scale(Vec3::splat(1.0)),
                        SpriteAnimation::new(HUMAN_RUN_FRAMES, 1.0 / 12.0),
                        Visibility::Hidden,
                        InheritedVisibility::default(),
                        ViewVisibility::default(),
                    ));
                    visual.spawn((
                        HumanJump,
                        Sprite::from_image(jump_image),
                        Transform::from_xyz(0.0, 18.0, 0.2).with_scale(Vec3::splat(1.0)),
                        SpriteAnimation::new(1, 1.0),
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
        Vec2::new(54.0, 14.0),
    );
}

pub(crate) fn cleanup_player(mut commands: Commands, query: Query<Entity, With<Player>>) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
}

pub(crate) fn has_ground_contact(hits: &ShapeHits) -> bool {
    hits.iter().any(|hit| hit.normal2.y < GROUND_NORMAL_LIMIT)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Query включает состояние игрока.
fn player_movement(
    mut commands: Commands,
    time: Res<Time>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    energy_config: Res<EnergyConfig>,
    season: Res<Season>,
    audio: Res<GameAudio>,
    settings: Res<AudioSettings>,
    mut query: Query<(
        Entity,
        &mut Player,
        &mut LinearVelocity,
        &ShapeHits,
        Option<&Grounded>,
        &mut CoyoteTime,
        &mut JumpBuffer,
        Option<&Mover>,
        Option<&mut Energy>,
        Option<&Riding>,
    )>,
) {
    let delta = time.delta_secs();

    for (
        entity,
        mut player,
        mut velocity,
        hits,
        grounded,
        mut coyote,
        mut jump_buffer,
        mover,
        mut energy,
        riding,
    ) in &mut query
    {
        if riding.is_some() {
            continue;
        }
        let mover = mover.copied().unwrap_or_default();
        let exhausted = energy.as_ref().is_some_and(|energy| energy.is_depleted());
        let mut direction = 0.0;
        if keyboard_input.pressed(KeyCode::ArrowLeft) {
            direction -= 1.0;
        }
        if keyboard_input.pressed(KeyCode::ArrowRight) {
            direction += 1.0;
        }
        if exhausted {
            // При нуле энергии игрок обязан отдохнуть, а не продолжать бег.
            direction = 0.0;
        }

        let is_grounded = has_ground_contact(hits);
        let target_speed = direction * mover.effective_speed(player.speed);
        let response = (1.0 - (-mover.effective_traction() * delta).exp()).clamp(0.0, 1.0);
        velocity.x += (target_speed - velocity.x) * response;
        if !is_grounded {
            velocity.x += season.physics().wind_force * delta;
        }

        if let Some(energy) = energy.as_mut()
            && direction != 0.0
            && is_grounded
        {
            energy.drain(energy_config.run_drain_per_second * delta);
        }

        if direction != 0.0 {
            player.facing = direction;
        }

        let was_grounded = grounded.is_some();
        if is_grounded && velocity.y <= 0.0 {
            if !was_grounded {
                commands.entity(entity).insert(Grounded);
                play_game_sound(&mut commands, &audio, &settings, GameSound::Land);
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

        if jump_buffer.0 > 0.0 && coyote.0 > 0.0 && velocity.y <= 0.0 && !exhausted {
            let can_jump = match energy.as_mut() {
                Some(energy) => energy.spend(energy_config.jump_cost),
                None => true,
            };
            jump_buffer.0 = 0.0;
            if can_jump {
                velocity.y = mover.effective_jump_force(player.jump_force);
                play_game_sound(&mut commands, &audio, &settings, GameSound::Jump);
                coyote.0 = 0.0;
                if was_grounded {
                    commands.entity(entity).remove::<Grounded>();
                }
            }
        }
    }
}

fn flip_visual(
    player_query: Query<&Player, (With<Player>, Without<PlayerVisual>)>,
    mut visual_query: Query<&mut Transform, (With<PlayerVisual>, Without<Player>)>,
) {
    for player in &player_query {
        for mut transform in &mut visual_query {
            transform.scale.x = if player.facing >= 0.0 { 1.0 } else { -1.0 };
        }
    }
}

/// Выбираем idle, run или jump по текущей скорости движения.
#[allow(clippy::type_complexity)] // Одна query переключает visibility всех поз героя.
fn update_human_pose(
    player_query: Query<&LinearVelocity, With<Player>>,
    mut visual_query: Query<
        (
            &mut Visibility,
            Has<HumanIdle>,
            Has<HumanRun>,
            Has<HumanJump>,
        ),
        (
            Without<Player>,
            Or<(With<HumanIdle>, With<HumanRun>, With<HumanJump>)>,
        ),
    >,
) {
    let pose = player_query
        .single()
        .map(|velocity| {
            if velocity.x.abs() > 1.0 {
                HumanPose::Run
            } else if velocity.y.abs() > 20.0 {
                HumanPose::Jump
            } else {
                HumanPose::Idle
            }
        })
        .unwrap_or(HumanPose::Idle);

    for (mut visibility, is_idle, is_run, is_jump) in &mut visual_query {
        let visible = (pose == HumanPose::Idle && is_idle)
            || (pose == HumanPose::Run && is_run)
            || (pose == HumanPose::Jump && is_jump);
        *visibility = if visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}
