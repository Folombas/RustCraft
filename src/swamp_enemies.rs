use avian2d::prelude::*;
use bevy::prelude::*;

use crate::audio::{AudioSettings, DamageEvent, GameAudio, GameSound, play_game_sound};
use crate::config::WorldConfig;
use crate::energy::Energy;
use crate::layers;
use crate::menu::GameState;
use crate::player::Player;
use crate::progression::ExperienceEvent;
use crate::terrain;
use crate::world::LevelRoot;

pub struct SwampEnemiesPlugin;

impl Plugin for SwampEnemiesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EnemyRegistry>()
            .init_resource::<CombatState>()
            .add_message::<EnemyDefeated>()
            .add_systems(OnEnter(GameState::Playing), spawn_enemies)
            .add_systems(OnExit(GameState::Playing), cleanup_enemies)
            .add_systems(
                Update,
                (
                    update_aggro_sensors,
                    enemy_ai,
                    update_projectiles,
                    player_attack,
                    handle_projectile_collisions,
                )
                    .chain()
                    .run_if(crate::menu::gameplay_active),
            );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyKind {
    Frog,
    Mermaid,
    Boss,
}

#[derive(Debug, Clone, Copy)]
pub struct EnemyStats {
    pub health: u32,
    pub damage: f32,
    pub speed: f32,
    pub aggro_radius: f32,
    pub attack_cooldown: f32,
}

#[derive(Resource, Debug, Clone)]
pub struct EnemyRegistry {
    pub frog: EnemyStats,
    pub mermaid: EnemyStats,
}

impl Default for EnemyRegistry {
    fn default() -> Self {
        Self {
            frog: EnemyStats {
                health: 3,
                damage: 8.0,
                speed: 95.0,
                aggro_radius: 360.0,
                attack_cooldown: 1.4,
            },
            mermaid: EnemyStats {
                health: 4,
                damage: 12.0,
                speed: 55.0,
                aggro_radius: 430.0,
                attack_cooldown: 2.0,
            },
        }
    }
}

#[derive(Component, Debug, Clone, Copy)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub health: u32,
    pub max_health: u32,
    pub damage: f32,
    pub speed: f32,
    pub aggro_radius: f32,
    pub attack_cooldown: f32,
}

impl Enemy {
    pub fn from_stats(kind: EnemyKind, stats: EnemyStats) -> Self {
        Self {
            kind,
            health: stats.health,
            max_health: stats.health,
            damage: stats.damage,
            speed: stats.speed,
            aggro_radius: stats.aggro_radius,
            attack_cooldown: stats.attack_cooldown,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum FrogState {
    #[default]
    Patrol,
    Chase,
    Attack,
    Return,
}

#[derive(Component, Debug, Clone, Copy)]
pub struct Frog {
    pub state: FrogState,
    pub direction: f32,
    pub home: Vec2,
    pub attack_timer: f32,
    pub jump_timer: f32,
}

impl Frog {
    pub fn new(home: Vec2) -> Self {
        Self {
            state: FrogState::Patrol,
            direction: 1.0,
            home,
            attack_timer: 0.0,
            jump_timer: 0.5,
        }
    }
}

/// Чистый AI-переход лягушки: Patrol → Chase → Attack → Return.
pub fn frog_next_state(
    state: FrogState,
    distance: f32,
    aggro_radius: f32,
    attack_ready: bool,
) -> FrogState {
    match state {
        FrogState::Patrol | FrogState::Return if distance <= aggro_radius => FrogState::Chase,
        FrogState::Chase if distance > aggro_radius * 1.5 => FrogState::Return,
        FrogState::Chase if distance <= 120.0 && attack_ready => FrogState::Attack,
        FrogState::Attack if !attack_ready => FrogState::Chase,
        FrogState::Attack if distance > 150.0 => FrogState::Chase,
        _ => state,
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum MermaidState {
    #[default]
    Lurk,
    Ambush,
    RangedAttack,
    Retreat,
}

#[derive(Component, Debug, Clone, Copy)]
pub struct Mermaid {
    pub state: MermaidState,
    pub home: Vec2,
    pub attack_timer: f32,
    pub submerged: bool,
}

impl Mermaid {
    pub fn new(home: Vec2) -> Self {
        Self {
            state: MermaidState::Lurk,
            home,
            attack_timer: 0.0,
            submerged: true,
        }
    }
}

/// Чистый AI-переход русалки: Lurk → Ambush → RangedAttack → Retreat.
pub fn mermaid_next_state(
    state: MermaidState,
    distance: f32,
    aggro_radius: f32,
    attack_ready: bool,
) -> MermaidState {
    match state {
        MermaidState::Lurk | MermaidState::Retreat if distance <= aggro_radius => {
            MermaidState::Ambush
        }
        MermaidState::Ambush if distance > aggro_radius * 1.4 => MermaidState::Lurk,
        MermaidState::Ambush if distance <= 300.0 && attack_ready => MermaidState::RangedAttack,
        MermaidState::RangedAttack if !attack_ready => MermaidState::Retreat,
        MermaidState::Retreat if distance > aggro_radius => MermaidState::Lurk,
        _ => state,
    }
}

#[derive(Component, Debug, Clone, Copy)]
pub struct WaterProjectile {
    pub velocity: Vec2,
    pub damage: f32,
    pub lifetime: f32,
}

#[derive(Component, Debug, Clone, Copy)]
pub struct AggroSensor {
    pub owner: Entity,
}

#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct EnemyDefeated {
    pub kind: EnemyKind,
    pub position: Vec2,
}

#[derive(Resource, Debug, Clone, Copy)]
pub struct CombatState {
    pub cooldown: f32,
}

impl Default for CombatState {
    fn default() -> Self {
        Self { cooldown: 0.0 }
    }
}

fn spawn_aggro_sensor(
    commands: &mut Commands,
    root: Entity,
    owner: Entity,
    radius: f32,
    position: Vec2,
) {
    commands.spawn((
        AggroSensor { owner },
        RigidBody::Static,
        Collider::circle(radius),
        Sensor,
        CollisionEventsEnabled,
        Transform::from_xyz(position.x, position.y, layers::PET),
        terrain::visibility_bundle(),
        ChildOf(root),
    ));
}

pub(crate) fn spawn_frog(
    commands: &mut Commands,
    asset_server: &AssetServer,
    root: Entity,
    config: &WorldConfig,
    stats: EnemyStats,
    x: f32,
) {
    let position = Vec2::new(x, terrain::terrain_height(config, x) + 28.0);
    let enemy = commands
        .spawn((
            Enemy::from_stats(EnemyKind::Frog, stats),
            Frog::new(position),
            RigidBody::Dynamic,
            Collider::rectangle(44.0, 34.0),
            LockedAxes::ROTATION_LOCKED,
            Sprite {
                image: asset_server.load("enemies/frog.png"),
                custom_size: Some(Vec2::new(44.0, 34.0)),
                ..default()
            },
            Transform::from_xyz(position.x, position.y, layers::PET),
            terrain::visibility_bundle(),
            ChildOf(root),
        ))
        .id();
    spawn_aggro_sensor(commands, root, enemy, stats.aggro_radius, position);
}

fn spawn_mermaid(
    commands: &mut Commands,
    asset_server: &AssetServer,
    root: Entity,
    config: &WorldConfig,
    stats: EnemyStats,
    x: f32,
) {
    let position = Vec2::new(x, config.ground_y() + 35.0);
    let enemy = commands
        .spawn((
            Enemy::from_stats(EnemyKind::Mermaid, stats),
            Mermaid::new(position),
            RigidBody::Dynamic,
            Collider::rectangle(38.0, 58.0),
            LockedAxes::ROTATION_LOCKED,
            Sprite {
                image: asset_server.load("enemies/frog.png"),
                custom_size: Some(Vec2::new(38.0, 58.0)),
                color: Color::srgb(0.45, 0.75, 0.85),
                ..default()
            },
            Transform::from_xyz(position.x, position.y, layers::PET),
            terrain::visibility_bundle(),
            ChildOf(root),
        ))
        .id();
    spawn_aggro_sensor(commands, root, enemy, stats.aggro_radius, position);
}

fn spawn_enemies(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    config: Res<WorldConfig>,
    registry: Res<EnemyRegistry>,
    roots: Query<Entity, With<LevelRoot>>,
) {
    let Ok(root) = roots.single() else {
        return;
    };
    for x in [1320.0, 1530.0, 1740.0] {
        spawn_frog(
            &mut commands,
            &asset_server,
            root,
            &config,
            registry.frog,
            x,
        );
    }
    for x in [1840.0, 2110.0] {
        spawn_mermaid(
            &mut commands,
            &asset_server,
            root,
            &config,
            registry.mermaid,
            x,
        );
    }
}

fn hurt_player(
    energy_query: &mut Query<&mut Energy, With<Player>>,
    damage: f32,
    damage_events: &mut MessageWriter<DamageEvent>,
) {
    if let Ok(mut energy) = energy_query.single_mut() {
        energy.drain(damage);
    }
    damage_events.write(DamageEvent);
}

#[allow(clippy::type_complexity)]
fn update_aggro_sensors(
    mut sensor_query: Query<(&AggroSensor, &mut Transform), (With<AggroSensor>, Without<Enemy>)>,
    enemy_query: Query<(&Enemy, &Transform), (With<Enemy>, Without<AggroSensor>)>,
) {
    for (sensor, mut sensor_transform) in &mut sensor_query {
        if let Ok((_, owner_transform)) = enemy_query.get(sensor.owner) {
            sensor_transform.translation = owner_transform.translation;
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn enemy_ai(
    mut commands: Commands,
    time: Res<Time>,
    player_query: Query<&Transform, With<Player>>,
    mut energy_query: Query<&mut Energy, With<Player>>,
    mut frog_query: Query<
        (&mut Frog, &mut Enemy, &mut Transform, &mut LinearVelocity),
        (Without<Player>, Without<Mermaid>),
    >,
    mut mermaid_query: Query<
        (
            &mut Mermaid,
            &mut Enemy,
            &mut Transform,
            &mut LinearVelocity,
        ),
        (Without<Player>, Without<Frog>),
    >,
    mut damage_events: MessageWriter<DamageEvent>,
    audio: Res<GameAudio>,
    settings: Res<AudioSettings>,
) {
    let Ok(player_transform) = player_query.single() else {
        return;
    };
    let player_position = player_transform.translation.truncate();
    let delta = time.delta_secs();

    for (mut frog, enemy, transform, mut velocity) in &mut frog_query {
        frog.attack_timer = (frog.attack_timer - delta).max(0.0);
        frog.jump_timer = (frog.jump_timer - delta).max(0.0);
        let distance = player_position.distance(transform.translation.truncate());
        frog.state = frog_next_state(
            frog.state,
            distance,
            enemy.aggro_radius,
            frog.attack_timer == 0.0,
        );
        let toward_player = (player_position.x - transform.translation.x).signum();
        match frog.state {
            FrogState::Patrol | FrogState::Return => {
                if (transform.translation.truncate() - frog.home).length() > 280.0 {
                    frog.direction *= -1.0;
                }
                velocity.x = frog.direction * enemy.speed * 0.35;
            }
            FrogState::Chase => {
                velocity.x = toward_player * enemy.speed;
                if frog.jump_timer == 0.0 && distance < 320.0 {
                    velocity.y = 270.0;
                    frog.jump_timer = 1.8;
                }
            }
            FrogState::Attack => {
                velocity.x = 0.0;
                if frog.attack_timer == 0.0 && distance <= 125.0 {
                    hurt_player(&mut energy_query, enemy.damage, &mut damage_events);
                    play_game_sound(&mut commands, &audio, &settings, GameSound::Frog);
                    frog.attack_timer = enemy.attack_cooldown;
                    frog.state = FrogState::Chase;
                }
            }
        }
    }

    for (mut mermaid, enemy, transform, mut velocity) in &mut mermaid_query {
        mermaid.attack_timer = (mermaid.attack_timer - delta).max(0.0);
        let distance = player_position.distance(transform.translation.truncate());
        mermaid.state = mermaid_next_state(
            mermaid.state,
            distance,
            enemy.aggro_radius,
            mermaid.attack_timer == 0.0,
        );
        mermaid.submerged = mermaid.state == MermaidState::Lurk;
        match mermaid.state {
            MermaidState::Lurk => {
                if (transform.translation.truncate() - mermaid.home).length() > 120.0 {
                    velocity.x =
                        (mermaid.home.x - transform.translation.x).signum() * enemy.speed * 0.3;
                } else {
                    velocity.x = 0.0;
                }
                velocity.y = -18.0;
            }
            MermaidState::Ambush => {
                velocity.y = 75.0;
                velocity.x = (player_position.x - transform.translation.x).signum() * enemy.speed;
            }
            MermaidState::RangedAttack => {
                velocity.x = 0.0;
                if mermaid.attack_timer == 0.0 {
                    let direction =
                        (player_position - transform.translation.truncate()).normalize_or_zero();
                    commands.spawn((
                        WaterProjectile {
                            velocity: direction * 260.0,
                            damage: enemy.damage,
                            lifetime: 4.0,
                        },
                        RigidBody::Dynamic,
                        Collider::circle(10.0),
                        Sensor,
                        CollisionEventsEnabled,
                        Sprite::from_color(Color::srgb(0.20, 0.55, 0.85), Vec2::splat(20.0)),
                        Transform::from_xyz(
                            transform.translation.x,
                            transform.translation.y,
                            layers::PET + 0.1,
                        ),
                        terrain::visibility_bundle(),
                    ));
                    play_game_sound(&mut commands, &audio, &settings, GameSound::Splash);
                    mermaid.attack_timer = enemy.attack_cooldown;
                    mermaid.state = MermaidState::Retreat;
                }
            }
            MermaidState::Retreat => {
                velocity.x = -(player_position.x - transform.translation.x).signum() * enemy.speed;
                velocity.y = -30.0;
            }
        }
    }
}

fn update_projectiles(
    mut commands: Commands,
    time: Res<Time>,
    mut query: Query<(Entity, &mut WaterProjectile, &mut Transform)>,
) {
    let delta = time.delta_secs();
    for (entity, mut projectile, mut transform) in &mut query {
        projectile.lifetime -= delta;
        transform.translation.x += projectile.velocity.x * delta;
        transform.translation.y += projectile.velocity.y * delta;
        if projectile.lifetime <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn player_attack(
    keyboard: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut commands: Commands,
    player_query: Query<&Transform, With<Player>>,
    mut enemy_query: Query<(Entity, &mut Enemy, &Transform), Without<Player>>,
    mut combat: ResMut<CombatState>,
    mut defeated: MessageWriter<EnemyDefeated>,
    mut xp_events: MessageWriter<ExperienceEvent>,
) {
    combat.cooldown = (combat.cooldown - time.delta_secs()).max(0.0);
    if !keyboard.just_pressed(KeyCode::KeyQ) || combat.cooldown > 0.0 {
        return;
    }
    let Ok(player_transform) = player_query.single() else {
        return;
    };
    let player_position = player_transform.translation.truncate();
    let target = enemy_query
        .iter()
        .filter(|(_, _, transform)| {
            player_position.distance(transform.translation.truncate()) <= 150.0
        })
        .min_by(|left, right| {
            let left_distance = player_position.distance(left.2.translation.truncate());
            let right_distance = player_position.distance(right.2.translation.truncate());
            left_distance.total_cmp(&right_distance)
        })
        .map(|(entity, _, _)| entity);
    let Some(entity) = target else {
        return;
    };
    let Ok((_, mut enemy, transform)) = enemy_query.get_mut(entity) else {
        return;
    };
    enemy.health = enemy.health.saturating_sub(1);
    combat.cooldown = 0.45;
    if enemy.health == 0 {
        let position = transform.translation.truncate();
        let kind = enemy.kind;
        commands.entity(entity).despawn();
        defeated.write(EnemyDefeated { kind, position });
        xp_events.write(ExperienceEvent {
            amount: if kind == EnemyKind::Boss { 100 } else { 20 },
        });
    }
}

fn handle_projectile_collisions(
    mut commands: Commands,
    mut collisions: MessageReader<CollisionStart>,
    projectile_query: Query<(Entity, &WaterProjectile), Without<Player>>,
    player_query: Query<Entity, With<Player>>,
    mut energy_query: Query<&mut Energy, With<Player>>,
    mut damage_events: MessageWriter<DamageEvent>,
) {
    for event in collisions.read() {
        for (entity, projectile) in &projectile_query {
            let other = if event.collider1 == entity {
                Some(event.collider2)
            } else if event.collider2 == entity {
                Some(event.collider1)
            } else {
                None
            };
            if other.is_some_and(|other| player_query.contains(other)) {
                if let Ok(mut energy) = energy_query.single_mut() {
                    energy.drain(projectile.damage);
                }
                damage_events.write(DamageEvent);
                commands.entity(entity).despawn();
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn cleanup_enemies(
    mut commands: Commands,
    query: Query<
        Entity,
        Or<(
            With<Frog>,
            With<Mermaid>,
            With<WaterProjectile>,
            With<AggroSensor>,
        )>,
    >,
) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
}
