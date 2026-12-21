use bevy::prelude::*;

use crate::audio::{AudioSettings, GameAudio, GameSound, play_game_sound};
use crate::movement::Mover;

pub struct SeasonPlugin;

impl Plugin for SeasonPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Season>()
            .init_resource::<DayPhase>()
            .init_resource::<SeasonClock>()
            .init_resource::<Weather>()
            .init_resource::<WeatherClock>()
            .add_message::<SeasonChanged>()
            .add_message::<WeatherChanged>()
            .add_systems(
                Update,
                (advance_seasons, advance_weather, apply_season_physics)
                    .chain()
                    .run_if(crate::menu::gameplay_active),
            );
    }
}

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum DayPhase {
    #[default]
    Day,
    Night,
}

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Season {
    #[default]
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub fn next(self) -> Self {
        match self {
            Self::Spring => Self::Summer,
            Self::Summer => Self::Autumn,
            Self::Autumn => Self::Winter,
            Self::Winter => Self::Spring,
        }
    }

    pub fn physics(self) -> SeasonPhysics {
        match self {
            Self::Spring => SeasonPhysics {
                traction: 20.0,
                speed_multiplier: 1.0,
                jump_multiplier: 1.10,
                wind_force: 0.0,
            },
            Self::Summer => SeasonPhysics {
                traction: 20.0,
                speed_multiplier: 1.0,
                jump_multiplier: 1.0,
                wind_force: 0.0,
            },
            Self::Autumn => SeasonPhysics {
                traction: 18.0,
                speed_multiplier: 1.0,
                jump_multiplier: 1.0,
                wind_force: 90.0,
            },
            Self::Winter => SeasonPhysics {
                traction: 2.0,
                speed_multiplier: 0.90,
                jump_multiplier: 0.95,
                wind_force: 0.0,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeasonPhysics {
    pub traction: f32,
    pub speed_multiplier: f32,
    pub jump_multiplier: f32,
    pub wind_force: f32,
}

#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct SeasonClock {
    pub elapsed_seconds: f32,
    pub seconds_per_day: f32,
    pub days_per_season: u32,
}

impl Default for SeasonClock {
    fn default() -> Self {
        Self {
            elapsed_seconds: 0.0,
            seconds_per_day: 1440.0,
            days_per_season: 7,
        }
    }
}

/// Возвращает true, если за кадр наступил новый сезон.
pub fn advance_season_clock(
    clock: &mut SeasonClock,
    season: &mut Season,
    delta_seconds: f32,
) -> bool {
    let season_seconds = (clock.seconds_per_day * clock.days_per_season as f32).max(1.0);
    clock.elapsed_seconds += delta_seconds.max(0.0);
    let mut changed = false;
    while clock.elapsed_seconds >= season_seconds {
        clock.elapsed_seconds -= season_seconds;
        *season = season.next();
        changed = true;
    }
    changed
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeasonChanged {
    pub from: Season,
    pub to: Season,
}

#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Weather {
    #[default]
    Clear,
    Rain,
    Storm,
    Fog,
}

impl Weather {
    pub fn next(self) -> Self {
        match self {
            Self::Clear => Self::Rain,
            Self::Rain => Self::Storm,
            Self::Storm => Self::Fog,
            Self::Fog => Self::Clear,
        }
    }

    pub fn visibility_multiplier(self) -> f32 {
        match self {
            Self::Clear => 1.0,
            Self::Rain => 0.85,
            Self::Storm => 0.65,
            Self::Fog => 0.45,
        }
    }

    /// Погода влияет на фон: дождь затемняет, туман добавляет серую дымку.
    pub fn apply_to_color(self, color: Color) -> Color {
        let rgba = color.to_srgba();
        match self {
            Self::Clear => color,
            Self::Rain => scale_color(rgba, 0.75),
            Self::Storm => scale_color(rgba, 0.55),
            Self::Fog => {
                let fog = Srgba::new(0.65, 0.68, 0.72, rgba.alpha);
                Srgba::new(
                    rgba.red + (fog.red - rgba.red) * 0.45,
                    rgba.green + (fog.green - rgba.green) * 0.45,
                    rgba.blue + (fog.blue - rgba.blue) * 0.45,
                    rgba.alpha,
                )
                .into()
            }
        }
    }

    pub fn moisture_gain_per_second(self) -> f32 {
        match self {
            Self::Rain => 8.0,
            Self::Storm => 12.0,
            Self::Clear | Self::Fog => 0.0,
        }
    }
}

fn scale_color(color: Srgba, factor: f32) -> Color {
    Color::srgba(
        color.red * factor,
        color.green * factor,
        color.blue * factor,
        color.alpha,
    )
}

#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct WeatherClock {
    pub elapsed_seconds: f32,
    pub seconds_between_changes: f32,
}

impl Default for WeatherClock {
    fn default() -> Self {
        Self {
            elapsed_seconds: 0.0,
            seconds_between_changes: 90.0,
        }
    }
}

pub fn advance_weather_clock(
    clock: &mut WeatherClock,
    weather: &mut Weather,
    delta_seconds: f32,
) -> bool {
    let interval = clock.seconds_between_changes.max(1.0);
    clock.elapsed_seconds += delta_seconds.max(0.0);
    let mut changed = false;
    while clock.elapsed_seconds >= interval {
        clock.elapsed_seconds -= interval;
        *weather = weather.next();
        changed = true;
    }
    changed
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeatherChanged {
    pub from: Weather,
    pub to: Weather,
}

fn advance_seasons(
    mut commands: Commands,
    time: Res<Time>,
    mut clock: ResMut<SeasonClock>,
    mut season: ResMut<Season>,
    mut changed: MessageWriter<SeasonChanged>,
    audio: Res<GameAudio>,
    settings: Res<AudioSettings>,
) {
    let from = *season;
    if advance_season_clock(&mut clock, &mut season, time.delta_secs()) {
        changed.write(SeasonChanged { from, to: *season });
        play_game_sound(&mut commands, &audio, &settings, GameSound::Season);
    }
}

fn advance_weather(
    time: Res<Time>,
    mut clock: ResMut<WeatherClock>,
    mut weather: ResMut<Weather>,
    mut changed: MessageWriter<WeatherChanged>,
) {
    let from = *weather;
    if advance_weather_clock(&mut clock, &mut weather, time.delta_secs()) {
        changed.write(WeatherChanged { from, to: *weather });
    }
}

fn apply_season_physics(season: Res<Season>, mut query: Query<&mut Mover>) {
    let physics = season.physics();
    for mut mover in &mut query {
        mover.season_speed_multiplier = physics.speed_multiplier;
        mover.season_jump_multiplier = physics.jump_multiplier;
        mover.traction = physics.traction;
    }
}
