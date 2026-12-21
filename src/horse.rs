use avian2d::math::RVec2;
use avian2d::prelude::*;
use bevy::prelude::*;

use crate::audio::{AudioSettings, GameAudio, GameSound, play_game_sound};
use crate::config::WorldConfig;
use crate::energy::Energy;
use crate::inventory::Inventory;
use crate::layers;
use crate::menu::GameState;
use crate::movement::Mover;
pub use crate::movement::Riding;
use crate::player::{CoyoteTime, Grounded, JumpBuffer, Player, has_ground_contact};
use crate::progression::ExperienceEvent;
use crate::terrain;

pub struct HorsePlugin;

impl Plugin for HorsePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HorseStatus>()
            .add_message::<HorseMounted>()
            .add_message::<HorseDismounted>()
            .add_message::<HorseFed>()
            .add_message::<HorseDrank>()
            .add_systems(OnEnter(GameState::Playing), spawn_horse)
            .add_systems(OnExit(GameState::Playing), cleanup_horse)
            .add_systems(
                Update,
                (
                    horse_input,
                    horse_movement,
                    update_horse_needs,
                    update_horse_hud,
                )
                    .chain()
                    .run_if(crate::menu::gameplay_active),
            )
            .add_systems(PostUpdate, sync_rider.run_if(crate::menu::gameplay_active));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorseState {
    Idle,
    Wandering,
    Following,
    Mounted,
    Eating,
    Tired,
}

#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Horse {
    pub hunger: f32,
    pub thirst: f32,
    pub affection: f32,
    pub stamina: f32,
    pub max_stamina: f32,
    pub state: HorseState,
    pub tamed: bool,
    pub has_rider: bool,
    care_timer: f32,
}

impl Default for Horse {
    fn default() -> Self {
        Self {
            hunger: 80.0,
            thirst: 80.0,
            affection: 0.0,
            stamina: 100.0,
            max_stamina: 100.0,
            state: HorseState::Idle,
            tamed: false,
            has_rider: false,
            care_timer: 0.0,
        }
    }
}

impl Horse {
    pub fn can_mount(&self) -> bool {
        self.state != HorseState::Tired
            && (self.tamed || self.affection >= 30.0)
            && self.hunger >= 20.0
            && self.thirst >= 20.0
            && self.stamina >= 10.0
    }

    pub fn feed(&mut self, food: HorseFood) {
        match food {
            HorseFood::Hay => self.hunger = (self.hunger + 35.0).min(100.0),
            HorseFood::Carrot => {
                self.hunger = (self.hunger + 20.0).min(100.0);
                self.thirst = (self.thirst + 5.0).min(100.0);
            }
        }
        self.affection = (self.affection + 10.0).min(100.0);
        self.tamed |= self.affection >= 100.0;
        self.state = HorseState::Eating;
        self.care_timer = 2.0;
    }

    pub fn drink(&mut self) {
        self.thirst = 100.0;
        self.affection = (self.affection + 2.0).min(100.0);
        self.tamed |= self.affection >= 100.0;
    }

    pub fn pet(&mut self) {
        self.affection = (self.affection + 5.0).min(100.0);
        self.tamed |= self.affection >= 100.0;
    }

    /// Трата выносливости верхом. Отрицательная сумма не восстанавливает ресурс.
    pub fn spend_stamina(&mut self, amount: f32) -> bool {
        if amount < 0.0 || self.stamina + 0.0001 < amount {
            return false;
        }
        self.stamina = (self.stamina - amount).max(0.0);
        if self.stamina == 0.0 {
            self.state = HorseState::Tired;
        }
        true
    }

    pub fn tick_needs(&mut self, delta: f32, mounted: bool) {
        self.hunger = (self.hunger - 0.5 * delta).max(0.0);
        self.thirst = (self.thirst - 0.8 * delta).max(0.0);
        if !mounted {
            self.stamina = (self.stamina + 8.0 * delta).min(self.max_stamina);
        }
        if self.care_timer > 0.0 {
            self.care_timer = (self.care_timer - delta).max(0.0);
            if self.care_timer == 0.0 && self.state == HorseState::Eating {
                self.state = HorseState::Idle;
            }
        }
        if self.hunger <= 0.0 || self.thirst <= 0.0 || self.stamina <= 0.0 {
            self.state = HorseState::Tired;
        } else if self.state == HorseState::Tired
            && self.hunger >= 20.0
            && self.thirst >= 20.0
            && self.stamina >= 20.0
        {
            self.state = HorseState::Idle;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorseFood {
    Hay,
    Carrot,
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct HorseMounted {
    pub horse: Entity,
    pub player: Entity,
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct HorseDismounted {
    pub horse: Entity,
    pub player: Entity,
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct HorseFed {
    pub horse: Entity,
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct HorseDrank {
    pub horse: Entity,
}

#[derive(Component)]
pub struct WaterPoint;

#[derive(Resource, Debug, Default)]
pub struct HorseStatus {
    pub message: String,
}

#[derive(Component)]
struct HorseRoot;

#[derive(Component)]
struct HorseHudRoot;

#[derive(Component)]
struct HorseHudText;

fn spawn_horse(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    config: Res<WorldConfig>,
    roots: Query<Entity, With<crate::world::LevelRoot>>,
) {
    let Ok(root) = roots.single() else {
        return;
    };
    let x = 500.0;
    let y = terrain::terrain_height(&config, x) + 35.0;
    let horse = commands
        .spawn((
            HorseRoot,
            Horse::default(),
            RigidBody::Dynamic,
            Collider::rectangle(110.0, 70.0),
            ShapeCaster::new(
                Collider::rectangle(100.0, 66.0),
                RVec2::ZERO,
                0.0,
                Dir2::NEG_Y,
            )
            .with_max_distance(6.0)
            .with_target_distance(1.0),
            CoyoteTime(0.0),
            JumpBuffer(0.0),
            Mover::default(),
            Sprite::from_color(Color::srgb(0.45, 0.25, 0.12), Vec2::new(110.0, 70.0)),
            Transform::from_xyz(x, y, layers::PET),
            Visibility::default(),
            InheritedVisibility::default(),
            ViewVisibility::default(),
            ChildOf(root),
        ))
        .id();
    commands.entity(horse).with_children(|parent| {
        parent.spawn((
            Sprite::from_color(Color::srgb(0.50, 0.28, 0.14), Vec2::new(42.0, 48.0)),
            Transform::from_xyz(38.0, 24.0, 0.1),
            Visibility::default(),
            InheritedVisibility::default(),
            ViewVisibility::default(),
        ));
    });

    commands.spawn((
        WaterPoint,
        Sprite::from_color(Color::srgb(0.20, 0.45, 0.70), Vec2::new(44.0, 30.0)),
        Transform::from_xyz(
            650.0,
            terrain::terrain_height(&config, 650.0) + 15.0,
            layers::FARM,
        ),
        Visibility::default(),
        InheritedVisibility::default(),
        ViewVisibility::default(),
        ChildOf(root),
    ));

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(24.0),
                top: Val::Px(170.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.07, 0.12, 0.75)),
            HorseHudRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Text::new("Лошадь"),
                TextFont {
                    font: asset_server.load("fonts/LiberationSans-Regular.ttf").into(),
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                HorseHudText,
            ));
        });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn horse_input(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    config: Res<WorldConfig>,
    mut player_query: Query<
        (
            Entity,
            &mut Transform,
            &mut LinearVelocity,
            &ShapeHits,
            Option<&Riding>,
        ),
        With<Player>,
    >,
    mut horse_query: Query<(Entity, &mut Horse, &Transform, &ShapeHits), Without<Player>>,
    water_query: Query<&Transform, (With<WaterPoint>, Without<Player>)>,
    mut inventory: ResMut<Inventory>,
    mut energy_query: Query<&mut Energy, With<Player>>,
    mut mounted_events: MessageWriter<HorseMounted>,
    mut dismounted_events: MessageWriter<HorseDismounted>,
    mut fed_events: MessageWriter<HorseFed>,
    mut drank_events: MessageWriter<HorseDrank>,
    mut xp_events: MessageWriter<ExperienceEvent>,
    audio: Res<GameAudio>,
    settings: Res<AudioSettings>,
    mut status: ResMut<HorseStatus>,
) {
    let Ok((player_entity, mut player_transform, mut player_velocity, player_hits, riding)) =
        player_query.single_mut()
    else {
        return;
    };
    let riding = riding.copied();
    let nearest = horse_query
        .iter()
        .filter_map(|(entity, _, transform, _)| {
            let distance = player_transform
                .translation
                .truncate()
                .distance(transform.translation.truncate());
            (distance <= 160.0).then_some((entity, distance))
        })
        .min_by(|left, right| left.1.total_cmp(&right.1))
        .map(|(entity, _)| entity);
    let Some(horse_entity) = nearest else {
        return;
    };
    let Ok((_, mut horse, horse_transform, horse_hits)) = horse_query.get_mut(horse_entity) else {
        return;
    };

    if keyboard.just_pressed(KeyCode::KeyH) {
        if let Some(riding) = riding {
            if riding.horse != horse_entity {
                return;
            }
            if !has_ground_contact(horse_hits) {
                status.message = "Спешивание возможно только на безопасной опоре.".to_string();
                return;
            }
            let x = horse_transform.translation.x - 80.0;
            *player_velocity = LinearVelocity::ZERO;
            player_transform.translation = Vec3::new(
                x,
                terrain::terrain_height(&config, x) + 46.0,
                layers::PLAYER,
            );
            commands
                .entity(player_entity)
                .remove::<Riding>()
                .remove::<ColliderDisabled>()
                .insert(RigidBody::Dynamic);
            horse.state = HorseState::Idle;
            horse.has_rider = false;
            dismounted_events.write(HorseDismounted {
                horse: horse_entity,
                player: player_entity,
            });
            xp_events.write(ExperienceEvent { amount: 5 });
            play_game_sound(&mut commands, &audio, &settings, GameSound::Horse);
            status.message = "Вы спешились.".to_string();
        } else {
            if !has_ground_contact(player_hits) || !horse.can_mount() {
                status.message =
                    "Лошадь пока не готова к езде: нужны опора, еда, вода и привязанность."
                        .to_string();
                return;
            }
            *player_velocity = LinearVelocity::ZERO;
            commands.entity(player_entity).insert((
                Riding {
                    horse: horse_entity,
                },
                ColliderDisabled,
                RigidBody::Kinematic,
            ));
            horse.state = HorseState::Mounted;
            horse.has_rider = true;
            mounted_events.write(HorseMounted {
                horse: horse_entity,
                player: player_entity,
            });
            xp_events.write(ExperienceEvent { amount: 10 });
            play_game_sound(&mut commands, &audio, &settings, GameSound::Horse);
            status.message = "Вы верхом. H — спешивание.".to_string();
        }
        return;
    }

    if keyboard.just_pressed(KeyCode::KeyE) {
        let food = if inventory.consume_hay() {
            Some(HorseFood::Hay)
        } else if inventory.carrots > 0 {
            inventory.consume_carrot();
            Some(HorseFood::Carrot)
        } else {
            None
        };
        if let Some(food) = food {
            horse.feed(food);
            fed_events.write(HorseFed {
                horse: horse_entity,
            });
            xp_events.write(ExperienceEvent { amount: 5 });
            play_game_sound(&mut commands, &audio, &settings, GameSound::Horse);
            status.message = "Лошадь покормлена.".to_string();
        } else {
            let near_water = water_query.iter().any(|transform| {
                horse_transform
                    .translation
                    .truncate()
                    .distance(transform.translation.truncate())
                    <= 140.0
            });
            if near_water {
                horse.drink();
                drank_events.write(HorseDrank {
                    horse: horse_entity,
                });
                xp_events.write(ExperienceEvent { amount: 2 });
                status.message = "Лошадь напилась.".to_string();
            } else {
                horse.pet();
                if let Ok(mut energy) = energy_query.single_mut() {
                    energy.drain(2.0);
                }
                xp_events.write(ExperienceEvent { amount: 3 });
                status.message = "Лошадь стала более привязана к вам.".to_string();
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn horse_movement(
    mut commands: Commands,
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    season: Res<crate::season::Season>,
    mut horse_query: Query<(
        Entity,
        &mut Horse,
        &mut LinearVelocity,
        &ShapeHits,
        Option<&Grounded>,
        &mut CoyoteTime,
        &mut JumpBuffer,
        &Mover,
    )>,
    mut player_energy: Query<&mut Energy, With<Player>>,
    mut xp_events: MessageWriter<ExperienceEvent>,
    audio: Res<GameAudio>,
    settings: Res<AudioSettings>,
) {
    let delta = time.delta_secs();
    for (entity, mut horse, mut velocity, hits, grounded, mut coyote, mut jump_buffer, mover) in
        &mut horse_query
    {
        if !horse.has_rider {
            continue;
        }
        let mut direction = 0.0;
        if keyboard.pressed(KeyCode::ArrowLeft) {
            direction -= 1.0;
        }
        if keyboard.pressed(KeyCode::ArrowRight) {
            direction += 1.0;
        }
        let is_grounded = has_ground_contact(hits);
        let base_speed = if horse.state == HorseState::Tired {
            160.0
        } else {
            450.0
        };
        let target = direction * base_speed * mover.effective_speed(1.0);
        let response = (1.0 - (-mover.effective_traction() * delta).exp()).clamp(0.0, 1.0);
        velocity.x += (target - velocity.x) * response;
        if !is_grounded {
            velocity.x += season.physics().wind_force * delta;
        }
        if direction != 0.0 {
            horse.stamina = (horse.stamina - 2.0 * delta).max(0.0);
            if let Ok(mut energy) = player_energy.single_mut() {
                energy.drain(0.4 * delta);
            }
        }

        let was_grounded = grounded.is_some();
        if is_grounded && velocity.y <= 0.0 {
            if !was_grounded {
                commands.entity(entity).insert(Grounded);
            }
            coyote.0 = 0.12;
        } else {
            if was_grounded {
                commands.entity(entity).remove::<Grounded>();
            }
            coyote.0 = (coyote.0 - delta).max(0.0);
        }
        if keyboard.just_pressed(KeyCode::ArrowUp) || keyboard.just_pressed(KeyCode::Space) {
            jump_buffer.0 = 0.12;
        } else {
            jump_buffer.0 = (jump_buffer.0 - delta).max(0.0);
        }
        if jump_buffer.0 > 0.0 && coyote.0 > 0.0 && velocity.y <= 0.0 && horse.stamina >= 8.0 {
            if !horse.spend_stamina(8.0) {
                continue;
            }
            velocity.y = 600.0 * mover.effective_jump_force(1.0);
            jump_buffer.0 = 0.0;
            coyote.0 = 0.0;
            if let Ok(mut energy) = player_energy.single_mut() {
                energy.drain(1.0);
            }
            xp_events.write(ExperienceEvent { amount: 1 });
            play_game_sound(&mut commands, &audio, &settings, GameSound::Jump);
            if was_grounded {
                commands.entity(entity).remove::<Grounded>();
            }
        }
        if horse.stamina <= 0.0 {
            horse.state = HorseState::Tired;
        }
    }
}

fn update_horse_needs(
    time: Res<Time>,
    player_query: Query<&Transform, With<Player>>,
    mut horse_query: Query<(&mut Horse, &mut LinearVelocity, &Transform), Without<Player>>,
) {
    let player_position = player_query
        .single()
        .ok()
        .map(|transform| transform.translation.truncate());
    for (mut horse, mut velocity, transform) in &mut horse_query {
        let mounted = horse.has_rider;
        horse.tick_needs(time.delta_secs(), mounted);
        if mounted {
            continue;
        }
        if horse.state == HorseState::Tired {
            velocity.x = 0.0;
        } else if horse.affection >= 60.0 {
            if let Some(player_position) = player_position {
                let distance = player_position.x - transform.translation.x;
                horse.state = HorseState::Following;
                velocity.x = if distance.abs() > 160.0 {
                    distance.signum() * 60.0
                } else {
                    0.0
                };
            }
        } else {
            horse.state = HorseState::Wandering;
            velocity.x = 0.0;
        }
    }
}

fn sync_rider(
    mut player_query: Query<(&Riding, &mut Transform), With<Player>>,
    horse_query: Query<(&Horse, &Transform), Without<Player>>,
) {
    for (riding, mut player_transform) in &mut player_query {
        if let Ok((_, horse_transform)) = horse_query.get(riding.horse) {
            player_transform.translation = horse_transform.translation + Vec3::new(0.0, 65.0, 0.2);
        }
    }
}

fn update_horse_hud(
    horse_query: Query<&Horse>,
    status: Res<HorseStatus>,
    mut text_query: Query<&mut Text, With<HorseHudText>>,
) {
    let Ok(horse) = horse_query.single() else {
        return;
    };
    for mut text in &mut text_query {
        text.0 = format!(
            "Лошадь: {} | еда {} | вода {} | привязанность {} | выносливость {}\n{}",
            horse.state_name(),
            horse.hunger.round() as u32,
            horse.thirst.round() as u32,
            horse.affection.round() as u32,
            horse.stamina.round() as u32,
            status.message
        );
    }
}

impl Horse {
    fn state_name(&self) -> &'static str {
        match self.state {
            HorseState::Idle => "ожидает",
            HorseState::Wandering => "бродит",
            HorseState::Following => "следует",
            HorseState::Mounted => "верхом",
            HorseState::Eating => "ест",
            HorseState::Tired => "устала",
        }
    }
}

#[allow(clippy::type_complexity)]
fn cleanup_horse(
    mut commands: Commands,
    query: Query<Entity, Or<(With<HorseRoot>, With<WaterPoint>, With<HorseHudRoot>)>>,
) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
}
