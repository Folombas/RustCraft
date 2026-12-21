use avian2d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::audio::{AudioSettings, GameAudio, GameSound, play_game_sound};
use crate::biomes::{Biome, BiomeMap, WaterBody};
use crate::inventory::{BaitKind, FishSpeciesId, Inventory};
use crate::menu::GameState;
use crate::movement::Riding;
use crate::player::Player;
use crate::progression::ExperienceEvent;
use crate::season::{DayPhase, Season, Weather};
use crate::terrain::SimpleRng;

pub struct FishingPlugin;

impl Plugin for FishingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FishRegistry>()
            .init_resource::<BaitRegistry>()
            .init_resource::<FishingConfig>()
            .init_resource::<FishingSkill>()
            .init_resource::<FishingLoadout>()
            .init_resource::<FishingState>()
            .add_message::<FishCaught>()
            .add_message::<FishingEscaped>()
            .add_message::<FishingSkillLeveled>()
            .add_systems(OnEnter(GameState::Playing), reset_fishing_state)
            .add_systems(OnEnter(GameState::Playing), spawn_hud)
            .add_systems(OnExit(GameState::Playing), cleanup_hud)
            .add_systems(
                Update,
                (fishing_system, update_hud)
                    .chain()
                    .run_if(crate::menu::gameplay_active),
            );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FishRarity {
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
}

impl FishRarity {
    pub fn xp_value(self) -> u32 {
        match self {
            Self::Common => 8,
            Self::Uncommon => 14,
            Self::Rare => 24,
            Self::Epic => 40,
            Self::Legendary => 80,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FishSpecies {
    pub id: FishSpeciesId,
    pub name: &'static str,
    pub rarity: FishRarity,
    pub weight: f32,
    pub difficulty: f32,
    pub base_chance: f32,
    pub biomes: &'static [Biome],
    pub seasons: &'static [Season],
    pub weathers: &'static [Weather],
    pub day_phase: Option<DayPhase>,
}

const LAKE: &[Biome] = &[Biome::Lake];
const SWAMP: &[Biome] = &[Biome::Swamp];
const LAKE_SWAMP: &[Biome] = &[Biome::Lake, Biome::Swamp];
const ALL_SEASONS: &[Season] = &[
    Season::Spring,
    Season::Summer,
    Season::Autumn,
    Season::Winter,
];
const ALL_WEATHER: &[Weather] = &[Weather::Clear, Weather::Rain, Weather::Storm, Weather::Fog];
const WARM_SEASONS: &[Season] = &[Season::Spring, Season::Summer];
const RAIN_WEATHER: &[Weather] = &[Weather::Rain, Weather::Storm];
const FOG_WEATHER: &[Weather] = &[Weather::Fog];

#[derive(Resource, Debug, Clone)]
pub struct FishRegistry {
    pub species: Vec<FishSpecies>,
}

impl Default for FishRegistry {
    fn default() -> Self {
        Self {
            species: vec![
                FishSpecies {
                    id: FishSpeciesId::MudPerch,
                    name: "Болотный окунь",
                    rarity: FishRarity::Common,
                    weight: 0.4,
                    difficulty: 0.25,
                    base_chance: 1.0,
                    biomes: SWAMP,
                    seasons: ALL_SEASONS,
                    weathers: ALL_WEATHER,
                    day_phase: None,
                },
                FishSpecies {
                    id: FishSpeciesId::SwampPike,
                    name: "Болотная щука",
                    rarity: FishRarity::Uncommon,
                    weight: 1.8,
                    difficulty: 0.45,
                    base_chance: 0.65,
                    biomes: SWAMP,
                    seasons: WARM_SEASONS,
                    weathers: ALL_WEATHER,
                    day_phase: None,
                },
                FishSpecies {
                    id: FishSpeciesId::GlassEel,
                    name: "Стеклянный угорь",
                    rarity: FishRarity::Rare,
                    weight: 1.1,
                    difficulty: 0.65,
                    base_chance: 0.35,
                    biomes: SWAMP,
                    seasons: ALL_SEASONS,
                    weathers: RAIN_WEATHER,
                    day_phase: Some(DayPhase::Night),
                },
                FishSpecies {
                    id: FishSpeciesId::LakeTrout,
                    name: "Озёрная форель",
                    rarity: FishRarity::Common,
                    weight: 0.8,
                    difficulty: 0.30,
                    base_chance: 1.0,
                    biomes: LAKE,
                    seasons: ALL_SEASONS,
                    weathers: ALL_WEATHER,
                    day_phase: None,
                },
                FishSpecies {
                    id: FishSpeciesId::SilverCarp,
                    name: "Серебряный карп",
                    rarity: FishRarity::Uncommon,
                    weight: 2.2,
                    difficulty: 0.40,
                    base_chance: 0.70,
                    biomes: LAKE,
                    seasons: ALL_SEASONS,
                    weathers: ALL_WEATHER,
                    day_phase: None,
                },
                FishSpecies {
                    id: FishSpeciesId::MoonPerch,
                    name: "Лунный окунь",
                    rarity: FishRarity::Rare,
                    weight: 0.7,
                    difficulty: 0.60,
                    base_chance: 0.40,
                    biomes: LAKE_SWAMP,
                    seasons: ALL_SEASONS,
                    weathers: ALL_WEATHER,
                    day_phase: Some(DayPhase::Night),
                },
                FishSpecies {
                    id: FishSpeciesId::StormBass,
                    name: "Грозовой бас",
                    rarity: FishRarity::Epic,
                    weight: 3.5,
                    difficulty: 0.80,
                    base_chance: 0.25,
                    biomes: LAKE,
                    seasons: WARM_SEASONS,
                    weathers: RAIN_WEATHER,
                    day_phase: None,
                },
                FishSpecies {
                    id: FishSpeciesId::FogRay,
                    name: "Туманный скат",
                    rarity: FishRarity::Epic,
                    weight: 4.0,
                    difficulty: 0.85,
                    base_chance: 0.22,
                    biomes: LAKE_SWAMP,
                    seasons: ALL_SEASONS,
                    weathers: FOG_WEATHER,
                    day_phase: None,
                },
                FishSpecies {
                    id: FishSpeciesId::EmberKoi,
                    name: "Угасающий карп",
                    rarity: FishRarity::Rare,
                    weight: 1.5,
                    difficulty: 0.70,
                    base_chance: 0.30,
                    biomes: LAKE,
                    seasons: &[Season::Autumn],
                    weathers: ALL_WEATHER,
                    day_phase: Some(DayPhase::Day),
                },
                FishSpecies {
                    id: FishSpeciesId::CrystalCarp,
                    name: "Хрустальный карп",
                    rarity: FishRarity::Epic,
                    weight: 2.8,
                    difficulty: 0.90,
                    base_chance: 0.18,
                    biomes: LAKE,
                    seasons: &[Season::Winter],
                    weathers: ALL_WEATHER,
                    day_phase: None,
                },
                FishSpecies {
                    id: FishSpeciesId::AbyssSturgeon,
                    name: "Бездонный осётр",
                    rarity: FishRarity::Legendary,
                    weight: 12.0,
                    difficulty: 1.10,
                    base_chance: 0.08,
                    biomes: LAKE_SWAMP,
                    seasons: ALL_SEASONS,
                    weathers: RAIN_WEATHER,
                    day_phase: Some(DayPhase::Night),
                },
                FishSpecies {
                    id: FishSpeciesId::LegendaryWaterDragon,
                    name: "Легендарный водяной дракон",
                    rarity: FishRarity::Legendary,
                    weight: 20.0,
                    difficulty: 1.35,
                    base_chance: 0.03,
                    biomes: LAKE,
                    seasons: &[Season::Winter],
                    weathers: &[Weather::Storm],
                    day_phase: Some(DayPhase::Night),
                },
            ],
        }
    }
}

impl FishRegistry {
    pub fn get(&self, id: FishSpeciesId) -> Option<&FishSpecies> {
        self.species.iter().find(|species| species.id == id)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Bait {
    pub kind: BaitKind,
    pub name: &'static str,
    pub consumable: bool,
    pub bite_speed: f32,
    pub difficulty_modifier: f32,
    pub favorite_species: &'static [FishSpeciesId],
}

const WORM_FAVORITES: &[FishSpeciesId] = &[
    FishSpeciesId::MudPerch,
    FishSpeciesId::LakeTrout,
    FishSpeciesId::SilverCarp,
];
const CORN_FAVORITES: &[FishSpeciesId] = &[FishSpeciesId::SilverCarp, FishSpeciesId::EmberKoi];
const BREAD_FAVORITES: &[FishSpeciesId] = &[FishSpeciesId::LakeTrout, FishSpeciesId::MoonPerch];
const SPINNER_FAVORITES: &[FishSpeciesId] = &[FishSpeciesId::SwampPike, FishSpeciesId::StormBass];
const WOBBLER_FAVORITES: &[FishSpeciesId] = &[
    FishSpeciesId::GlassEel,
    FishSpeciesId::FogRay,
    FishSpeciesId::AbyssSturgeon,
];
const LEGENDARY_FAVORITES: &[FishSpeciesId] = &[
    FishSpeciesId::CrystalCarp,
    FishSpeciesId::LegendaryWaterDragon,
];

#[derive(Resource, Debug, Clone)]
pub struct BaitRegistry {
    pub baits: Vec<Bait>,
}

impl Default for BaitRegistry {
    fn default() -> Self {
        Self {
            baits: vec![
                Bait {
                    kind: BaitKind::Worm,
                    name: "Червь",
                    consumable: true,
                    bite_speed: 1.0,
                    difficulty_modifier: 0.0,
                    favorite_species: WORM_FAVORITES,
                },
                Bait {
                    kind: BaitKind::Corn,
                    name: "Кукуруза",
                    consumable: true,
                    bite_speed: 0.85,
                    difficulty_modifier: -0.05,
                    favorite_species: CORN_FAVORITES,
                },
                Bait {
                    kind: BaitKind::Bread,
                    name: "Хлеб",
                    consumable: true,
                    bite_speed: 0.90,
                    difficulty_modifier: -0.03,
                    favorite_species: BREAD_FAVORITES,
                },
                Bait {
                    kind: BaitKind::Spinner,
                    name: "Блесна",
                    consumable: false,
                    bite_speed: 1.25,
                    difficulty_modifier: 0.08,
                    favorite_species: SPINNER_FAVORITES,
                },
                Bait {
                    kind: BaitKind::Wobbler,
                    name: "Воблер",
                    consumable: false,
                    bite_speed: 1.15,
                    difficulty_modifier: -0.10,
                    favorite_species: WOBBLER_FAVORITES,
                },
                Bait {
                    kind: BaitKind::LegendaryLure,
                    name: "Легендарная приманка",
                    consumable: false,
                    bite_speed: 1.50,
                    difficulty_modifier: -0.20,
                    favorite_species: LEGENDARY_FAVORITES,
                },
            ],
        }
    }
}

impl BaitRegistry {
    pub fn get(&self, kind: BaitKind) -> &Bait {
        self.baits
            .iter()
            .find(|bait| bait.kind == kind)
            .unwrap_or(&self.baits[0])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RodKind {
    Basic,
    Carbon,
    Master,
}

#[derive(Debug, Clone, Copy)]
pub struct RodSpec {
    pub kind: RodKind,
    pub name: &'static str,
    pub cast_range: f32,
    pub line_strength: f32,
    pub reel_power: f32,
    pub unlock_level: u32,
}

#[derive(Resource, Debug, Clone)]
pub struct FishingConfig {
    pub rods: Vec<RodSpec>,
    pub cast_seconds: f32,
    pub min_bite_seconds: f32,
    pub max_bite_seconds: f32,
}

impl Default for FishingConfig {
    fn default() -> Self {
        Self {
            rods: vec![
                RodSpec {
                    kind: RodKind::Basic,
                    name: "Базовая удочка",
                    cast_range: 220.0,
                    line_strength: 1.0,
                    reel_power: 1.0,
                    unlock_level: 1,
                },
                RodSpec {
                    kind: RodKind::Carbon,
                    name: "Углеродная удочка",
                    cast_range: 300.0,
                    line_strength: 1.25,
                    reel_power: 1.20,
                    unlock_level: 3,
                },
                RodSpec {
                    kind: RodKind::Master,
                    name: "Мастерская удочка",
                    cast_range: 380.0,
                    line_strength: 1.50,
                    reel_power: 1.40,
                    unlock_level: 5,
                },
            ],
            cast_seconds: 0.8,
            min_bite_seconds: 1.5,
            max_bite_seconds: 5.0,
        }
    }
}

impl FishingConfig {
    pub fn rod(&self, kind: RodKind) -> &RodSpec {
        self.rods
            .iter()
            .find(|rod| rod.kind == kind)
            .unwrap_or(&self.rods[0])
    }
}

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct FishingLoadout {
    pub rod: RodKind,
    pub bait: BaitKind,
}

impl Default for FishingLoadout {
    fn default() -> Self {
        Self {
            rod: RodKind::Basic,
            bait: BaitKind::Worm,
        }
    }
}

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct FishingSkill {
    pub xp: u32,
    pub level: u32,
    pub next_level: u32,
}

impl Default for FishingSkill {
    fn default() -> Self {
        Self {
            xp: 0,
            level: 1,
            next_level: 100,
        }
    }
}

impl FishingSkill {
    pub fn add_xp(&mut self, amount: u32) -> u32 {
        self.xp = self.xp.saturating_add(amount);
        let mut levels = 0;
        while self.xp >= self.next_level.max(1) {
            self.xp -= self.next_level.max(1);
            self.level = self.level.saturating_add(1);
            self.next_level = self.next_level.saturating_mul(2).max(1);
            levels += 1;
        }
        levels
    }

    pub fn add_catch(&mut self, rarity: FishRarity) -> u32 {
        self.add_xp(rarity.xp_value())
    }

    pub fn difficulty_multiplier(self) -> f32 {
        (1.0 - (self.level.saturating_sub(1) as f32 * 0.05)).max(0.50)
    }

    pub fn unlocked_rod(self, rod: &RodSpec) -> bool {
        self.level >= rod.unlock_level
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FishingMinigameState {
    Idle,
    Casting,
    WaitingForBite,
    Reeling,
    Caught,
    Escaped,
}

#[derive(Debug, Clone, Copy)]
pub struct FishingMinigame {
    pub state: FishingMinigameState,
    pub timer: f32,
    pub tension: f32,
    pub progress: f32,
    pub species: Option<FishSpeciesId>,
}

impl Default for FishingMinigame {
    fn default() -> Self {
        Self {
            state: FishingMinigameState::Idle,
            timer: 0.0,
            tension: 0.0,
            progress: 0.0,
            species: None,
        }
    }
}

impl FishingMinigame {
    pub fn casting(seconds: f32) -> Self {
        Self {
            state: FishingMinigameState::Casting,
            timer: seconds.max(0.0),
            ..Default::default()
        }
    }

    pub fn start_reeling(species: FishSpeciesId) -> Self {
        Self {
            state: FishingMinigameState::Reeling,
            tension: 0.15,
            species: Some(species),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinigameResult {
    Continue,
    Caught,
    Escaped,
}

/// Чистый шаг вываживания: удержание растит прогресс и натяжение, пауза его снимает.
pub fn tick_reeling(
    game: &mut FishingMinigame,
    delta_seconds: f32,
    reeling: bool,
    species: &FishSpecies,
    rod: &RodSpec,
    bait: &Bait,
    skill: &FishingSkill,
) -> MinigameResult {
    if game.state != FishingMinigameState::Reeling || game.species != Some(species.id) {
        return MinigameResult::Continue;
    }
    let delta = delta_seconds.max(0.0);
    let difficulty =
        (species.difficulty + bait.difficulty_modifier).max(0.05) * skill.difficulty_multiplier();
    if reeling {
        game.progress += delta * (0.24 * rod.reel_power / difficulty);
        game.tension += delta * (0.20 + difficulty * 0.12) / rod.line_strength;
    } else {
        game.tension = (game.tension - delta * 0.32).max(0.0);
        game.progress = (game.progress - delta * 0.025).max(0.0);
    }
    game.tension = game.tension.clamp(0.0, 1.0);
    game.progress = game.progress.clamp(0.0, 1.0);

    if game.tension >= 1.0 {
        game.state = FishingMinigameState::Escaped;
        MinigameResult::Escaped
    } else if game.progress >= 1.0 {
        game.state = FishingMinigameState::Caught;
        MinigameResult::Caught
    } else {
        MinigameResult::Continue
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FishingConditions {
    pub biome: Biome,
    pub season: Season,
    pub weather: Weather,
    pub day_phase: DayPhase,
}

pub fn species_available(species: &FishSpecies, conditions: FishingConditions) -> bool {
    species.biomes.contains(&conditions.biome)
        && species.seasons.contains(&conditions.season)
        && species.weathers.contains(&conditions.weather)
        && species
            .day_phase
            .is_none_or(|phase| phase == conditions.day_phase)
}

/// Взвешенный выбор рыбы с учётом среды и предпочтений приманки.
pub fn choose_fish(
    registry: &FishRegistry,
    bait: &Bait,
    conditions: FishingConditions,
    rng: &mut SimpleRng,
) -> Option<FishSpecies> {
    let mut total = 0.0;
    let mut candidates = Vec::new();
    for species in &registry.species {
        if !species_available(species, conditions) {
            continue;
        }
        let favorite = if bait.favorite_species.contains(&species.id) {
            2.0
        } else {
            1.0
        };
        let weight = species.base_chance * favorite;
        if weight > 0.0 {
            total += weight;
            candidates.push((*species, weight));
        }
    }
    if total <= 0.0 {
        return None;
    }
    let mut roll = rng.range(0.0, total);
    for (species, weight) in candidates {
        roll -= weight;
        if roll <= 0.0 {
            return Some(species);
        }
    }
    registry
        .species
        .iter()
        .find(|species| species_available(species, conditions))
        .copied()
}

#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct FishCaught {
    pub species: FishSpeciesId,
    pub weight: f32,
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct FishingEscaped;

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct FishingSkillLeveled {
    pub level: u32,
}

#[derive(Resource, Debug, Clone)]
pub struct FishingState {
    pub minigame: FishingMinigame,
    pub near_water: Option<Entity>,
    pub rng_seed: u64,
    pub message: String,
}

impl Default for FishingState {
    fn default() -> Self {
        Self {
            minigame: FishingMinigame::default(),
            near_water: None,
            rng_seed: 42,
            message: "G — заброс удочки возле воды".to_string(),
        }
    }
}

#[derive(SystemParam)]
struct FishingContext<'w, 's> {
    registry: Res<'w, FishRegistry>,
    baits: Res<'w, BaitRegistry>,
    config: Res<'w, FishingConfig>,
    loadout: ResMut<'w, FishingLoadout>,
    map: Res<'w, BiomeMap>,
    season: Res<'w, Season>,
    weather: Res<'w, Weather>,
    day_phase: Res<'w, DayPhase>,
    audio: Res<'w, GameAudio>,
    settings: Res<'w, AudioSettings>,
    player_query: Query<'w, 's, (&'static Transform, Has<Riding>), With<Player>>,
    water_query: Query<'w, 's, (Entity, &'static WaterBody, &'static Transform), Without<Player>>,
}

pub fn give_starter_kit(inventory: &mut Inventory) {
    if BaitKind::ALL
        .into_iter()
        .all(|kind| inventory.bait_count(kind) == 0)
    {
        inventory.collect_bait(BaitKind::Worm, 5);
        inventory.collect_bait(BaitKind::Corn, 2);
        inventory.collect_bait(BaitKind::Spinner, 1);
        inventory.collect_bait(BaitKind::Wobbler, 1);
    }
}

#[allow(clippy::too_many_arguments)]
fn fishing_system(
    mut commands: Commands,
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<FishingState>,
    mut skill: ResMut<FishingSkill>,
    mut inventory: ResMut<Inventory>,
    mut context: FishingContext,
    mut collision_start: MessageReader<CollisionStart>,
    mut collision_end: MessageReader<CollisionEnd>,
    mut caught_events: MessageWriter<FishCaught>,
    mut escaped_events: MessageWriter<FishingEscaped>,
    mut xp_events: MessageWriter<ExperienceEvent>,
    mut skill_events: MessageWriter<FishingSkillLeveled>,
) {
    for event in collision_start.read() {
        for (water, _, _) in &context.water_query {
            let other = if event.collider1 == water {
                Some(event.collider2)
            } else if event.collider2 == water {
                Some(event.collider1)
            } else {
                None
            };
            if other.is_some_and(|entity| context.player_query.contains(entity)) {
                state.near_water = Some(water);
            }
        }
    }
    for event in collision_end.read() {
        for (water, _, _) in &context.water_query {
            let other = if event.collider1 == water {
                Some(event.collider2)
            } else if event.collider2 == water {
                Some(event.collider1)
            } else {
                None
            };
            if other.is_some_and(|entity| context.player_query.contains(entity))
                && state.near_water == Some(water)
            {
                state.near_water = None;
            }
        }
    }

    let Ok((player_transform, riding)) = context.player_query.single() else {
        return;
    };
    if riding {
        state.minigame = FishingMinigame::default();
        return;
    }
    let player_position = player_transform.translation.truncate();

    if keyboard.just_pressed(KeyCode::KeyZ) {
        let unlocked = context
            .config
            .rods
            .iter()
            .filter(|rod| skill.unlocked_rod(rod))
            .map(|rod| rod.kind)
            .collect::<Vec<_>>();
        if !unlocked.is_empty() {
            let next = unlocked
                .iter()
                .position(|kind| *kind == context.loadout.rod)
                .map(|index| unlocked[(index + 1) % unlocked.len()])
                .unwrap_or(unlocked[0]);
            context.loadout.rod = next;
            state.message = format!("Снасть: {}", context.config.rod(next).name);
        }
    }
    if keyboard.just_pressed(KeyCode::KeyX) {
        let owned = BaitKind::ALL
            .into_iter()
            .filter(|kind| inventory.bait_count(*kind) > 0)
            .collect::<Vec<_>>();
        if !owned.is_empty() {
            let next = owned
                .iter()
                .position(|kind| *kind == context.loadout.bait)
                .map(|index| owned[(index + 1) % owned.len()])
                .unwrap_or(owned[0]);
            context.loadout.bait = next;
            state.message = format!("Приманка: {}", context.baits.get(next).name);
        }
    }

    let rod = context.config.rod(context.loadout.rod);
    let bait = context.baits.get(context.loadout.bait);
    let nearby_water = state
        .near_water
        .and_then(|entity| context.water_query.get(entity).ok().map(|_| entity))
        .or_else(|| {
            context
                .water_query
                .iter()
                .filter(|(_, body, transform)| {
                    player_position.distance(transform.translation.truncate())
                        <= body.radius + rod.cast_range
                })
                .min_by(|left, right| {
                    let left_distance = player_position.distance(left.2.translation.truncate());
                    let right_distance = player_position.distance(right.2.translation.truncate());
                    left_distance.total_cmp(&right_distance)
                })
                .map(|(entity, _, _)| entity)
        });

    let delta = time.delta_secs();
    match state.minigame.state {
        FishingMinigameState::Idle => {
            if keyboard.just_pressed(KeyCode::KeyG) {
                let Some(water) = nearby_water else {
                    state.message = "Подойдите к воде болота, озера или реки.".to_string();
                    return;
                };
                if bait.consumable && !inventory.consume_bait(bait.kind) {
                    state.message = "Нет расходуемой приманки.".to_string();
                    return;
                }
                state.near_water = Some(water);
                state.minigame = FishingMinigame::casting(context.config.cast_seconds);
                state.message = "Заброс...".to_string();
                play_game_sound(
                    &mut commands,
                    &context.audio,
                    &context.settings,
                    GameSound::Splash,
                );
            }
        }
        FishingMinigameState::Casting => {
            state.minigame.timer -= delta;
            if state.minigame.timer <= 0.0 {
                let mut rng = SimpleRng::new(state.rng_seed);
                let spread =
                    (context.config.max_bite_seconds - context.config.min_bite_seconds).max(0.0);
                state.minigame.timer = context.config.min_bite_seconds
                    + rng.range(0.0, spread) / bait.bite_speed.max(0.1);
                state.rng_seed = rng.0;
                state.minigame.state = FishingMinigameState::WaitingForBite;
                state.message = "Ожидание поклёвки...".to_string();
            }
        }
        FishingMinigameState::WaitingForBite => {
            state.minigame.timer -= delta;
            if state.minigame.timer <= 0.0 {
                let conditions = FishingConditions {
                    biome: context.map.current,
                    season: *context.season,
                    weather: *context.weather,
                    day_phase: *context.day_phase,
                };
                let mut rng = SimpleRng::new(state.rng_seed);
                if let Some(species) = choose_fish(&context.registry, bait, conditions, &mut rng) {
                    state.rng_seed = rng.0;
                    state.minigame = FishingMinigame::start_reeling(species.id);
                    state.message = format!(
                        "Клюёт: {}! Удерживайте G и отпускайте при натяжении.",
                        species.name
                    );
                    play_game_sound(
                        &mut commands,
                        &context.audio,
                        &context.settings,
                        GameSound::Bite,
                    );
                } else {
                    state.minigame.state = FishingMinigameState::Escaped;
                    state.minigame.timer = 1.0;
                    state.message = "В этом месте нет подходящей рыбы.".to_string();
                }
            }
        }
        FishingMinigameState::Reeling => {
            let Some(species) = state
                .minigame
                .species
                .and_then(|id| context.registry.get(id).copied())
            else {
                state.minigame = FishingMinigame::default();
                return;
            };
            if keyboard.just_pressed(KeyCode::KeyG) {
                play_game_sound(
                    &mut commands,
                    &context.audio,
                    &context.settings,
                    GameSound::Reel,
                );
            }
            let result = tick_reeling(
                &mut state.minigame,
                delta,
                keyboard.pressed(KeyCode::KeyG),
                &species,
                rod,
                bait,
                &skill,
            );
            match result {
                MinigameResult::Continue => {}
                MinigameResult::Caught => {
                    inventory.collect_fish(species.id, 1);
                    let levels = skill.add_catch(species.rarity);
                    caught_events.write(FishCaught {
                        species: species.id,
                        weight: species.weight,
                    });
                    xp_events.write(ExperienceEvent {
                        amount: species.rarity.xp_value(),
                    });
                    if levels > 0 {
                        skill_events.write(FishingSkillLeveled { level: skill.level });
                    }
                    state.minigame.state = FishingMinigameState::Caught;
                    state.minigame.timer = 1.5;
                    state.message = format!("Поймана: {} ({} кг)", species.name, species.weight);
                    play_game_sound(
                        &mut commands,
                        &context.audio,
                        &context.settings,
                        GameSound::Victory,
                    );
                }
                MinigameResult::Escaped => {
                    escaped_events.write(FishingEscaped);
                    state.minigame.state = FishingMinigameState::Escaped;
                    state.minigame.timer = 1.0;
                    state.message = "Леска перегружена — рыба сорвалась!".to_string();
                    play_game_sound(
                        &mut commands,
                        &context.audio,
                        &context.settings,
                        GameSound::Damage,
                    );
                }
            }
        }
        FishingMinigameState::Caught | FishingMinigameState::Escaped => {
            state.minigame.timer -= delta;
            if state.minigame.timer <= 0.0 {
                state.minigame = FishingMinigame::default();
                state.message = "G — заброс удочки возле воды".to_string();
            }
        }
    }
}

#[derive(Component)]
struct FishingHudRoot;

#[derive(Component)]
struct FishingHudText;

fn reset_fishing_state(mut state: ResMut<FishingState>) {
    *state = FishingState::default();
}

fn spawn_hud(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(24.0),
                bottom: Val::Px(120.0),
                width: Val::Px(360.0),
                padding: UiRect::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.08, 0.12, 0.78)),
            FishingHudRoot,
        ))
        .with_children(|root| {
            root.spawn((
                ImageNode::new(asset_server.load("fishing/fish.png")),
                Node {
                    width: Val::Px(42.0),
                    height: Val::Px(58.0),
                    ..default()
                },
            ));
            root.spawn((
                Text::new("Рыбалка: G — заброс | Z/X — снасть/приманка"),
                TextFont {
                    font: asset_server.load("fonts/LiberationSans-Regular.ttf").into(),
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                FishingHudText,
            ));
        });
}

fn update_hud(
    state: Res<FishingState>,
    skill: Res<FishingSkill>,
    config: Res<FishingConfig>,
    baits: Res<BaitRegistry>,
    loadout: Res<FishingLoadout>,
    mut query: Query<&mut Text, With<FishingHudText>>,
) {
    let rod = config.rod(loadout.rod);
    let bait = baits.get(loadout.bait);
    for mut text in &mut query {
        text.0 = format!(
            "Рыбалка | навык {} | {}\nПриманка: {}\n{}\nНатяжение: {}% | вываживание: {}",
            skill.level,
            if skill.unlocked_rod(rod) {
                rod.name
            } else {
                "Снасть заблокирована"
            },
            bait.name,
            state.message,
            (state.minigame.tension * 100.0).round() as u32,
            (state.minigame.progress * 100.0).round() as u32
        );
    }
}

fn cleanup_hud(mut commands: Commands, query: Query<Entity, With<FishingHudRoot>>) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
}
