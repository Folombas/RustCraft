use avian2d::prelude::*;
use bevy::prelude::*;

use crate::audio::{AudioSettings, DamageEvent, GameAudio, GameSound, play_game_sound};
use crate::config::WorldConfig;
use crate::energy::Energy;
use crate::inventory::{BaitKind, Inventory};
use crate::layers;
use crate::menu::GameState;
use crate::player::Player;
use crate::swamp_enemies::{
    Enemy, EnemyDefeated, EnemyKind, EnemyRegistry, EnemyStats, WaterProjectile, spawn_frog,
};
use crate::terrain;
use crate::world::LevelRoot;

pub struct VodyanoyBossPlugin;

impl Plugin for VodyanoyBossPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BossConfig>()
            .add_message::<BossDefeated>()
            .add_systems(OnEnter(GameState::Playing), spawn_boss)
            .add_systems(OnExit(GameState::Playing), cleanup_boss)
            .add_systems(
                Update,
                (
                    update_boss_phases,
                    boss_ai,
                    update_geysers,
                    handle_boss_defeated,
                )
                    .chain()
                    .run_if(crate::menu::gameplay_active),
            );
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum BossPhase {
    #[default]
    Phase1,
    Phase2,
    Phase3,
    Defeated,
}

#[derive(Component, Debug, Clone, Copy)]
pub struct VodyanoyBoss {
    pub phase: BossPhase,
    pub attack_timer: f32,
    pub special_timer: f32,
    pub active: bool,
}

impl Default for VodyanoyBoss {
    fn default() -> Self {
        Self {
            phase: BossPhase::Phase1,
            attack_timer: 1.0,
            special_timer: 4.0,
            active: true,
        }
    }
}

#[derive(Resource, Debug, Clone, Copy)]
pub struct BossConfig {
    pub max_health: u32,
    pub damage: f32,
    pub speed: f32,
    pub aggro_radius: f32,
    pub attack_cooldown: f32,
    pub arena_min_x: f32,
    pub arena_max_x: f32,
}

impl Default for BossConfig {
    fn default() -> Self {
        Self {
            max_health: 12,
            damage: 18.0,
            speed: 75.0,
            aggro_radius: 520.0,
            attack_cooldown: 2.4,
            arena_min_x: 1900.0,
            arena_max_x: 2200.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BossAttack {
    WaterWave,
    Geyser,
    Frenzy,
}

pub fn boss_phase_for_health(health: u32, max_health: u32) -> BossPhase {
    if health == 0 {
        return BossPhase::Defeated;
    }
    let fraction = health as f32 / max_health.max(1) as f32;
    if fraction > 0.66 {
        BossPhase::Phase1
    } else if fraction > 0.33 {
        BossPhase::Phase2
    } else {
        BossPhase::Phase3
    }
}

pub fn boss_attack_kind(phase: BossPhase) -> BossAttack {
    match phase {
        BossPhase::Phase1 => BossAttack::WaterWave,
        BossPhase::Phase2 => BossAttack::Geyser,
        BossPhase::Phase3 => BossAttack::Frenzy,
        BossPhase::Defeated => BossAttack::WaterWave,
    }
}

pub fn boss_attack_interval(phase: BossPhase, base_seconds: f32) -> f32 {
    let multiplier = match phase {
        BossPhase::Phase1 => 1.0,
        BossPhase::Phase2 => 0.75,
        BossPhase::Phase3 => 0.50,
        BossPhase::Defeated => 1.0,
    };
    (base_seconds * multiplier).max(0.35)
}

#[derive(Component)]
pub struct BossGate;

#[derive(Component)]
struct BossArenaSensor;

#[derive(Component, Debug, Clone, Copy)]
struct Geyser {
    timer: f32,
    damage: f32,
    radius: f32,
}

#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct BossDefeated {
    pub position: Vec2,
}

fn spawn_boss(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    world: Res<WorldConfig>,
    config: Res<BossConfig>,
    roots: Query<Entity, With<LevelRoot>>,
) {
    let Ok(root) = roots.single() else {
        return;
    };
    let x = (config.arena_min_x + config.arena_max_x) * 0.5;
    let y = terrain::terrain_height(&world, x) + 65.0;
    let stats = EnemyStats {
        health: config.max_health,
        damage: config.damage,
        speed: config.speed,
        aggro_radius: config.aggro_radius,
        attack_cooldown: config.attack_cooldown,
    };
    commands.spawn((
        Enemy::from_stats(EnemyKind::Boss, stats),
        VodyanoyBoss::default(),
        RigidBody::Dynamic,
        Collider::rectangle(120.0, 110.0),
        LockedAxes::ROTATION_LOCKED,
        Sprite {
            image: asset_server.load("enemies/frog.png"),
            custom_size: Some(Vec2::new(120.0, 110.0)),
            color: Color::srgb(0.35, 0.60, 0.50),
            ..default()
        },
        Transform::from_xyz(x, y, layers::PLAYER - 0.1),
        terrain::visibility_bundle(),
        ChildOf(root),
    ));

    let gate_x = config.arena_max_x;
    commands.spawn((
        BossGate,
        RigidBody::Static,
        Collider::rectangle(30.0, 500.0),
        Sprite::from_color(Color::srgb(0.20, 0.30, 0.24), Vec2::new(30.0, 500.0)),
        Transform::from_xyz(
            gate_x,
            terrain::terrain_height(&world, gate_x) + 250.0,
            layers::TILEMAP,
        ),
        terrain::visibility_bundle(),
        ChildOf(root),
    ));
    commands.spawn((
        BossArenaSensor,
        RigidBody::Static,
        Collider::rectangle(400.0, 320.0),
        Sensor,
        CollisionEventsEnabled,
        Transform::from_xyz(x, terrain::terrain_height(&world, x) + 120.0, layers::PET),
        terrain::visibility_bundle(),
        ChildOf(root),
    ));
}

fn update_boss_phases(mut query: Query<(&mut VodyanoyBoss, &mut Enemy)>) {
    for (mut boss, enemy) in &mut query {
        boss.phase = boss_phase_for_health(enemy.health, enemy.max_health);
        if enemy.health == 0 {
            boss.phase = BossPhase::Defeated;
            boss.active = false;
        }
    }
}

fn spawn_water_shot(
    commands: &mut Commands,
    position: Vec2,
    direction: Vec2,
    damage: f32,
    speed: f32,
) {
    commands.spawn((
        WaterProjectile {
            velocity: direction.normalize_or_zero() * speed,
            damage,
            lifetime: 4.0,
        },
        RigidBody::Dynamic,
        Collider::circle(12.0),
        Sensor,
        CollisionEventsEnabled,
        Sprite::from_color(Color::srgb(0.18, 0.52, 0.82), Vec2::splat(24.0)),
        Transform::from_xyz(position.x, position.y, layers::PET + 0.1),
        terrain::visibility_bundle(),
    ));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn boss_ai(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    time: Res<Time>,
    world: Res<WorldConfig>,
    config: Res<BossConfig>,
    registry: Res<EnemyRegistry>,
    player_query: Query<&Transform, With<Player>>,
    mut boss_query: Query<
        (
            &mut VodyanoyBoss,
            &mut Enemy,
            &Transform,
            &mut LinearVelocity,
            &ChildOf,
        ),
        Without<Player>,
    >,
    audio: Res<GameAudio>,
    settings: Res<AudioSettings>,
) {
    let Ok(player_transform) = player_query.single() else {
        return;
    };
    let player_position = player_transform.translation.truncate();
    let delta = time.delta_secs();
    for (mut boss, enemy, transform, mut velocity, child) in &mut boss_query {
        if !boss.active || boss.phase == BossPhase::Defeated {
            continue;
        }
        boss.attack_timer = (boss.attack_timer - delta).max(0.0);
        boss.special_timer = (boss.special_timer - delta).max(0.0);
        let position = transform.translation.truncate();
        let distance = player_position.distance(position);
        if distance > enemy.aggro_radius {
            velocity.x = 0.0;
            continue;
        }
        let toward_player = (player_position.x - position.x).signum();
        let phase_speed = match boss.phase {
            BossPhase::Phase1 => 0.65,
            BossPhase::Phase2 => 0.85,
            BossPhase::Phase3 => 1.25,
            BossPhase::Defeated => 0.0,
        };
        velocity.x = if distance > 180.0 {
            toward_player * enemy.speed * phase_speed
        } else {
            0.0
        };

        if boss.phase == BossPhase::Phase1 && boss.special_timer == 0.0 {
            spawn_frog(
                &mut commands,
                &asset_server,
                child.parent(),
                &world,
                registry.frog,
                position.x - 100.0,
            );
            boss.special_timer = 7.0;
        }

        if boss.attack_timer == 0.0 {
            match boss_attack_kind(boss.phase) {
                BossAttack::WaterWave => {
                    let direction = player_position - position;
                    spawn_water_shot(&mut commands, position, direction, enemy.damage, 300.0);
                }
                BossAttack::Geyser => {
                    commands.spawn((
                        Geyser {
                            timer: 1.1,
                            damage: enemy.damage,
                            radius: 75.0,
                        },
                        RigidBody::Static,
                        Collider::circle(75.0),
                        Sensor,
                        CollisionEventsEnabled,
                        Sprite::from_color(
                            Color::srgba(0.25, 0.60, 0.85, 0.65),
                            Vec2::new(70.0, 180.0),
                        ),
                        Transform::from_xyz(
                            player_position.x,
                            terrain::terrain_height(&world, player_position.x) + 90.0,
                            layers::RIVER,
                        ),
                        terrain::visibility_bundle(),
                    ));
                }
                BossAttack::Frenzy => {
                    for angle in [-0.35_f32, 0.0, 0.35] {
                        let base = (player_position - position).normalize_or_zero();
                        let direction = Vec2::new(
                            base.x * angle.cos() - base.y * angle.sin(),
                            base.x * angle.sin() + base.y * angle.cos(),
                        );
                        spawn_water_shot(
                            &mut commands,
                            position,
                            direction,
                            enemy.damage * 0.7,
                            390.0,
                        );
                    }
                }
            }
            play_game_sound(&mut commands, &audio, &settings, GameSound::Boss);
            boss.attack_timer = boss_attack_interval(boss.phase, config.attack_cooldown);
        }
    }
}

#[allow(clippy::type_complexity)]
fn update_geysers(
    mut commands: Commands,
    time: Res<Time>,
    player_query: Query<&Transform, With<Player>>,
    mut geyser_query: Query<
        (Entity, &mut Geyser, &Transform),
        (Without<Player>, Without<VodyanoyBoss>),
    >,
    mut energy_query: Query<&mut Energy, With<Player>>,
    mut damage_events: MessageWriter<DamageEvent>,
) {
    let Ok(player_transform) = player_query.single() else {
        return;
    };
    let player_position = player_transform.translation.truncate();
    for (entity, mut geyser, transform) in &mut geyser_query {
        geyser.timer -= time.delta_secs();
        if geyser.timer <= 0.0 {
            if player_position.distance(transform.translation.truncate()) <= geyser.radius {
                if let Ok(mut energy) = energy_query.single_mut() {
                    energy.drain(geyser.damage);
                }
                damage_events.write(DamageEvent);
            }
            commands.entity(entity).despawn();
        }
    }
}

fn handle_boss_defeated(
    mut commands: Commands,
    mut defeated: MessageReader<EnemyDefeated>,
    mut boss_defeated: MessageWriter<BossDefeated>,
    gate_query: Query<Entity, With<BossGate>>,
    mut inventory: ResMut<Inventory>,
) {
    for event in defeated.read() {
        if event.kind != EnemyKind::Boss {
            continue;
        }
        inventory.collect_bait(BaitKind::LegendaryLure, 1);
        boss_defeated.write(BossDefeated {
            position: event.position,
        });
        for gate in &gate_query {
            commands.entity(gate).despawn();
        }
    }
}

#[allow(clippy::type_complexity)]
fn cleanup_boss(
    mut commands: Commands,
    query: Query<
        Entity,
        Or<(
            With<VodyanoyBoss>,
            With<BossGate>,
            With<Geyser>,
            With<BossArenaSensor>,
        )>,
    >,
) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
}
