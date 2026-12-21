use bevy::prelude::*;

use crate::animation::SpriteAnimation;
use crate::config::WorldConfig;
use crate::inventory::Inventory;
use crate::layers;
use crate::menu::GameState;
use crate::player::Player;
use crate::shadows::{ShadowTarget, spawn_shadow};
use crate::terrain;

pub const PET_TAMING_CARROTS: u32 = 3;
pub const PET_FULLNESS_MAX: f32 = 100.0;
const PET_FEED_FULLNESS: f32 = 40.0;
const PET_FULLNESS_DRAIN_PER_SECOND: f32 = 0.5;
const PET_INTERACTION_RADIUS: f32 = 120.0;
const RABBIT_FRAME_SIZE: UVec2 = UVec2::new(32, 26);
const RABBIT_RUN_FRAMES: usize = 6;
const RABBIT_IDLE_FRAMES: usize = 10;

pub struct PetPlugin;

impl Plugin for PetPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PetStatus>()
            .add_systems(OnEnter(GameState::Playing), spawn_pet)
            .add_systems(OnEnter(GameState::Playing), spawn_pet_hud)
            .add_systems(OnExit(GameState::Playing), cleanup_pet)
            .add_systems(
                Update,
                (
                    follow_pet,
                    feed_pet,
                    flip_pet_visual,
                    update_pet_pose,
                    update_pet_hud,
                )
                    .chain()
                    .run_if(in_state(GameState::Playing)),
            );
    }
}

/// Состояние домашнего зайки. Пока trust меньше нормы, он остаётся диким.
#[derive(Component, Debug, Clone)]
pub struct Pet {
    pub tamed: bool,
    pub trust: u32,
    pub fullness: f32,
    pub moving: bool,
    pub facing: f32,
}

impl Default for Pet {
    fn default() -> Self {
        Self {
            tamed: false,
            trust: 0,
            fullness: 35.0,
            moving: false,
            facing: -1.0,
        }
    }
}

impl Pet {
    pub fn can_follow(&self) -> bool {
        self.tamed && self.fullness > 0.0
    }

    pub fn can_feed(&self) -> bool {
        !self.tamed || self.fullness < 95.0
    }

    pub fn tick(&mut self, delta_seconds: f32) {
        if self.tamed {
            self.fullness =
                (self.fullness - PET_FULLNESS_DRAIN_PER_SECOND * delta_seconds).max(0.0);
        }
    }

    /// Кормление вызывается только после проверки запаса моркови в инвентаре.
    pub fn feed(&mut self) {
        self.trust = (self.trust + 1).min(PET_TAMING_CARROTS);
        self.fullness = (self.fullness + PET_FEED_FULLNESS).min(PET_FULLNESS_MAX);
        if self.trust >= PET_TAMING_CARROTS {
            self.tamed = true;
        }
    }
}

#[derive(Resource, Debug, Clone)]
pub struct PetStatus {
    pub near: bool,
    pub message: String,
}

impl Default for PetStatus {
    fn default() -> Self {
        Self {
            near: false,
            message: "Подойдите к зайке и нажмите F, чтобы дать морковку.".to_string(),
        }
    }
}

#[derive(Component)]
struct PetVisual;

#[derive(Component)]
struct PetIdle;

#[derive(Component)]
struct PetRun;

#[derive(Component)]
struct PetHudRoot;

#[derive(Component)]
struct PetHudText;

fn text_font(asset_server: &AssetServer, size: f32) -> TextFont {
    TextFont {
        font: asset_server.load("fonts/LiberationSans-Regular.ttf").into(),
        font_size: FontSize::Px(size),
        ..default()
    }
}

fn spawn_pet(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
    config: Res<WorldConfig>,
    mut status: ResMut<PetStatus>,
) {
    *status = PetStatus::default();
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
    let run_image = asset_server.load("pet/rabbit_run.png");
    let idle_image = asset_server.load("pet/rabbit_idle.png");

    let pet_entity = commands
        .spawn((
            Pet::default(),
            ShadowTarget,
            Transform::from_xyz(
                config.player_spawn.x - 100.0,
                terrain::terrain_height(&config, config.player_spawn.x - 100.0) + 23.0,
                layers::PET,
            ),
            Visibility::default(),
            InheritedVisibility::default(),
            ViewVisibility::default(),
        ))
        .with_children(|parent| {
            parent
                .spawn((
                    PetVisual,
                    Transform::default(),
                    Visibility::default(),
                    InheritedVisibility::default(),
                    ViewVisibility::default(),
                ))
                .with_children(|visual| {
                    visual.spawn((
                        PetIdle,
                        Sprite::from_atlas_image(
                            idle_image,
                            TextureAtlas {
                                layout: idle_layout,
                                index: 0,
                            },
                        ),
                        Transform::from_xyz(0.0, 9.5, 0.0).with_scale(Vec3::splat(2.5)),
                        SpriteAnimation::new(RABBIT_IDLE_FRAMES, 0.2),
                        Visibility::default(),
                        InheritedVisibility::default(),
                        ViewVisibility::default(),
                    ));
                    visual.spawn((
                        PetRun,
                        Sprite::from_atlas_image(
                            run_image,
                            TextureAtlas {
                                layout: run_layout,
                                index: 0,
                            },
                        ),
                        Transform::from_xyz(0.0, 9.5, 0.1).with_scale(Vec3::splat(2.5)),
                        SpriteAnimation::new(RABBIT_RUN_FRAMES, 1.0 / 12.0),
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
        pet_entity,
        Vec2::new(44.0, 12.0),
    );
}

fn spawn_pet_hud(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(24.0),
                bottom: Val::Px(24.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                ..default()
            },
            PetHudRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Text::new("Зайка: дикий"),
                text_font(&asset_server, 21.0),
                TextColor(Color::WHITE),
                PetHudText,
            ));
        });
}

#[allow(clippy::type_complexity)] // Фильтры обеспечивают disjoint access к Transform.
fn follow_pet(
    time: Res<Time>,
    player_query: Query<(&Player, &GlobalTransform), (With<Player>, Without<Pet>)>,
    mut pet_query: Query<(&mut Pet, &mut Transform), Without<Player>>,
) {
    let Ok((player, player_transform)) = player_query.single() else {
        return;
    };
    let player_position = player_transform.translation().truncate();

    for (mut pet, mut transform) in &mut pet_query {
        pet.tick(time.delta_secs());
        if !pet.can_follow() {
            pet.moving = false;
            continue;
        }

        let target = player_position + Vec2::new(-player.facing * 82.0, -23.0);
        let offset = target - transform.translation.truncate();
        let distance = offset.length();
        pet.moving = distance > 8.0;
        if offset.x.abs() > 1.0 {
            pet.facing = offset.x.signum();
        }
        if pet.moving {
            let step = (220.0 * time.delta_secs()).min(distance);
            transform.translation.x += offset.x / distance * step;
            transform.translation.y += offset.y / distance * step;
        }
    }
}

fn feed_pet(
    keyboard: Res<ButtonInput<KeyCode>>,
    player_query: Query<&GlobalTransform, (With<Player>, Without<Pet>)>,
    mut pet_query: Query<(&mut Pet, &GlobalTransform), Without<Player>>,
    mut inventory: ResMut<Inventory>,
    mut status: ResMut<PetStatus>,
) {
    let (Ok(player), Ok((mut pet, pet_transform))) =
        (player_query.single(), pet_query.single_mut())
    else {
        return;
    };
    let near = player
        .translation()
        .truncate()
        .distance(pet_transform.translation().truncate())
        <= PET_INTERACTION_RADIUS;
    status.near = near;

    if !keyboard.just_pressed(KeyCode::KeyF) {
        return;
    }
    if !near {
        status.message = "Подойдите ближе к зайке.".to_string();
        return;
    }
    if !pet.can_feed() {
        status.message = "Зайка уже сыт.".to_string();
        return;
    }
    if !inventory.consume_carrot() {
        status.message = "В инвентаре нет моркови. Сначала соберите урожай.".to_string();
        return;
    }

    pet.feed();
    status.message = if pet.tamed {
        "Зайка приручен! Теперь он будет следовать за вами.".to_string()
    } else {
        format!(
            "Доверие зайки: {}/{}. Кормите его морковью.",
            pet.trust, PET_TAMING_CARROTS
        )
    };
}

fn flip_pet_visual(
    pet_query: Query<&Pet, (With<Pet>, Without<PetVisual>)>,
    mut visual_query: Query<&mut Transform, (With<PetVisual>, Without<Pet>)>,
) {
    for pet in &pet_query {
        for mut transform in &mut visual_query {
            // Исходные кадры зайки смотрят влево.
            transform.scale.x = if pet.facing >= 0.0 { -1.0 } else { 1.0 };
        }
    }
}

#[allow(clippy::type_complexity)] // Одна query переключает visibility поз питомца.
fn update_pet_pose(
    pet_query: Query<&Pet, With<Pet>>,
    mut visual_query: Query<
        (&mut Visibility, Has<PetIdle>, Has<PetRun>),
        (Without<Pet>, Or<(With<PetIdle>, With<PetRun>)>),
    >,
) {
    let moving = pet_query.single().map(|pet| pet.moving).unwrap_or(false);
    for (mut visibility, is_idle, is_run) in &mut visual_query {
        let visible = if moving { is_run } else { is_idle };
        *visibility = if visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

fn update_pet_hud(
    status: Res<PetStatus>,
    inventory: Res<Inventory>,
    pet_query: Query<&Pet, With<Pet>>,
    mut text_query: Query<&mut Text, With<PetHudText>>,
) {
    let Ok(pet) = pet_query.single() else {
        return;
    };
    let state = if pet.tamed {
        "приручён"
    } else {
        "дикий"
    };
    for mut text in &mut text_query {
        text.0 = format!(
            "Зайка: {} | Доверие: {}/{} | Сытость: {:.0}%\nF — кормить морковью | Морковь: {}\n{}",
            state, pet.trust, PET_TAMING_CARROTS, pet.fullness, inventory.carrots, status.message
        );
    }
}

#[allow(clippy::type_complexity)] // Cleanup объединяет корень питомца и его HUD.
fn cleanup_pet(mut commands: Commands, roots: Query<Entity, Or<(With<Pet>, With<PetHudRoot>)>>) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}
