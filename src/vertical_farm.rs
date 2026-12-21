use bevy::prelude::*;

use crate::menu::GameState;
use crate::season::{Season, Weather};

pub struct VerticalFarmPlugin;

impl Plugin for VerticalFarmPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<CropHarvested>()
            .add_systems(Update, update_moisture.run_if(in_state(GameState::Playing)));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CropKind {
    Carrot,
    Grape,
}

impl CropKind {
    pub fn grow_seconds(self) -> f32 {
        match self {
            Self::Carrot => 12.0,
            Self::Grape => 20.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrowthStage {
    Seed,
    Sprout,
    Growing,
    Ripe,
}

impl GrowthStage {
    fn from_fraction(fraction: f32) -> Self {
        if fraction >= 1.0 {
            Self::Ripe
        } else if fraction >= 0.66 {
            Self::Growing
        } else if fraction >= 0.33 {
            Self::Sprout
        } else {
            Self::Seed
        }
    }
}

/// Опора грядки определяет, можно ли выращивать культуру в текущем сезоне.
/// Platform/HangingPot/Cave/Greenhouse подключаются вместе с размещением грядок.
#[allow(dead_code)]
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlotSupport {
    Ground,
    Platform,
    HangingPot,
    Wall,
    Cave,
    Greenhouse,
}

#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct WaterLevel {
    pub current: f32,
    pub max: f32,
}

impl Default for WaterLevel {
    fn default() -> Self {
        Self {
            current: 100.0,
            max: 100.0,
        }
    }
}

impl WaterLevel {
    pub fn fraction(&self) -> f32 {
        (self.current / self.max.max(1.0)).clamp(0.0, 1.0)
    }

    pub fn add(&mut self, amount: f32) {
        self.current = (self.current + amount.max(0.0)).min(self.max);
    }

    pub fn drain(&mut self, amount: f32) {
        self.current = (self.current - amount.max(0.0)).max(0.0);
    }
}

/// Общий компонент культуры. `CarrotPlant` в farm.rs остаётся alias для
/// обратной совместимости с существенными механиками и тестами.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Crop {
    pub kind: CropKind,
    pub growth: f32,
    pub ripe: bool,
    pub stage: GrowthStage,
}

impl Crop {
    pub fn new(growth: f32) -> Self {
        Self::new_kind(CropKind::Carrot, growth)
    }

    pub fn new_kind(kind: CropKind, growth: f32) -> Self {
        let grow_seconds = kind.grow_seconds();
        let growth = growth.clamp(0.0, grow_seconds);
        let ripe = growth >= grow_seconds;
        Self {
            kind,
            growth,
            ripe,
            stage: GrowthStage::from_fraction(growth / grow_seconds),
        }
    }

    pub fn growth_fraction(&self) -> f32 {
        (self.growth / self.kind.grow_seconds()).clamp(0.0, 1.0)
    }

    pub fn tick(&mut self, delta_seconds: f32) {
        if self.ripe {
            return;
        }
        let grow_seconds = self.kind.grow_seconds();
        self.growth = (self.growth + delta_seconds.max(0.0)).min(grow_seconds);
        self.ripe = self.growth >= grow_seconds;
        self.stage = GrowthStage::from_fraction(self.growth_fraction());
    }

    /// Возвращает true только при первом сборе спелой культуры.
    pub fn harvest(&mut self) -> bool {
        if !self.ripe {
            return false;
        }
        self.ripe = false;
        self.growth = 0.0;
        self.stage = GrowthStage::Seed;
        true
    }
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CropHarvested {
    pub entity: Entity,
    pub kind: CropKind,
}

pub fn crop_size(kind: CropKind, growth_fraction: f32) -> Vec2 {
    let fraction = growth_fraction.clamp(0.0, 1.0);
    match kind {
        CropKind::Carrot => Vec2::new(30.0, 18.0 + 58.0 * fraction),
        CropKind::Grape => Vec2::new(36.0, 20.0 + 100.0 * fraction),
    }
}

/// Множитель роста с учётом опоры, погоды и наличия воды.
pub fn growth_multiplier(
    season: Season,
    weather: Weather,
    support: PlotSupport,
    water: &WaterLevel,
) -> f32 {
    if water.fraction() <= 0.0 {
        return 0.0;
    }
    let seasonal = match season {
        Season::Spring => 1.5,
        Season::Summer => 0.75,
        Season::Autumn => 1.0,
        Season::Winter => match support {
            PlotSupport::Cave | PlotSupport::Greenhouse => 1.0,
            _ => 0.0,
        },
    };
    let weather_factor = match weather {
        Weather::Rain | Weather::Storm => 1.25,
        Weather::Fog => 0.90,
        Weather::Clear => 1.0,
    };
    seasonal * weather_factor
}

fn update_moisture(
    time: Res<Time>,
    season: Res<Season>,
    weather: Res<Weather>,
    mut query: Query<&mut WaterLevel>,
) {
    let evaporation = match *season {
        Season::Spring => 0.5,
        Season::Summer => 2.5,
        Season::Autumn => 1.0,
        Season::Winter => 0.0,
    };
    let rain = weather.moisture_gain_per_second();
    for mut water in &mut query {
        water.add(rain * time.delta_secs());
        water.drain(evaporation * time.delta_secs());
    }
}

/// Создаёт вертикальную культуру относительно опоры-стенки или горшка.
pub fn spawn_vertical_crop(
    commands: &mut Commands,
    asset_server: &AssetServer,
    parent: Entity,
    kind: CropKind,
    growth: f32,
) -> Entity {
    let crop = Crop::new_kind(kind, growth);
    let image = match kind {
        CropKind::Carrot => asset_server.load("farm/carrot.png"),
        CropKind::Grape => asset_server.load("farm/grape.png"),
    };
    let size = crop_size(kind, crop.growth_fraction());
    commands
        .spawn((
            crop,
            Sprite {
                image,
                custom_size: Some(size),
                ..default()
            },
            Transform::from_xyz(0.0, size.y / 2.0, 0.01),
            Visibility::default(),
            InheritedVisibility::default(),
            ViewVisibility::default(),
            ChildOf(parent),
        ))
        .id()
}
