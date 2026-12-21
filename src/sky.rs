use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use std::f32::consts::PI;
use std::time::Duration;

use crate::biome;
use crate::biomes::BiomeMap;
use crate::camera::CameraPosition;
use crate::config::WorldConfig;
use crate::layers;
use crate::season::{DayPhase, Weather};

pub const DAY_CYCLE_SECONDS: f32 = 1440.0;

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        let mut day_timer = Timer::from_seconds(DAY_CYCLE_SECONDS, TimerMode::Repeating);
        // Начинаем с утра, а не с тёмного рассветного кадра.
        day_timer.set_elapsed(Duration::from_secs_f32(DAY_CYCLE_SECONDS * 0.15));
        app.insert_resource(DayNightCycle { timer: day_timer })
            .insert_resource(SunLight::default())
            .add_systems(Startup, (spawn_sky, spawn_clouds))
            .add_systems(Update, (update_sky, move_clouds).chain());
    }
}

#[derive(Resource)]
struct DayNightCycle {
    timer: Timer,
}

/// Направление на солнце и его текущая интенсивность для 2D-теней.
#[derive(Resource, Debug, Clone, Copy)]
pub struct SunLight {
    pub direction: Vec2,
    pub intensity: f32,
}

impl Default for SunLight {
    fn default() -> Self {
        Self {
            direction: Vec2::new(-0.5, 1.0).normalize(),
            intensity: 1.0,
        }
    }
}

#[derive(Component)]
struct Sun;

#[derive(Component)]
struct Moon;

#[derive(Component)]
struct Star {
    x_frac: f32,
    y_frac: f32,
}

#[derive(Component)]
struct Cloud {
    speed: f32,
    width: f32,
    x_frac: f32,
    y_frac: f32,
}

#[derive(Component)]
struct NightOverlay;

// ===== Ключевые кадры (как в web-games) =====
// [t, r, g, b] где t 0..1
const SKY_KEYS: &[(f32, f32, f32, f32)] = &[
    (0.00, 255.0, 140.0, 0.0),   // рассвет
    (0.10, 135.0, 206.0, 235.0), // утро
    (0.40, 135.0, 206.0, 235.0), // день
    (0.50, 255.0, 120.0, 50.0),  // закат
    (0.57, 44.0, 42.0, 94.0),    // сумерки
    (0.66, 11.0, 16.0, 38.0),    // ночь
    (0.86, 8.0, 11.0, 30.0),     // глубокая ночь
    (0.94, 44.0, 42.0, 94.0),    // предрассветные сумерки
    (1.00, 255.0, 140.0, 0.0),   // снова рассвет
];

// Освещённость: 1 = день, 0 = глубокая ночь
const LIGHT_KEYS: &[(f32, f32)] = &[
    (0.00, 0.35),
    (0.10, 1.0),
    (0.40, 1.0),
    (0.50, 0.35),
    (0.58, 0.08),
    (0.66, 0.0),
    (0.88, 0.0),
    (0.95, 0.15),
    (1.00, 0.35),
];

pub(crate) fn sample_sky(t: f32) -> Color {
    for i in 0..SKY_KEYS.len() - 1 {
        let a = SKY_KEYS[i];
        let b = SKY_KEYS[i + 1];
        if t >= a.0 && t <= b.0 {
            let p = (t - a.0) / ((b.0 - a.0).max(0.0001));
            let r = (a.1 + (b.1 - a.1) * p) / 255.0;
            let g = (a.2 + (b.2 - a.2) * p) / 255.0;
            let bl = (a.3 + (b.3 - a.3) * p) / 255.0;
            return Color::srgb(r, g, bl);
        }
    }
    Color::srgb(0.53, 0.81, 0.92)
}

pub(crate) fn sample_light(t: f32) -> f32 {
    for i in 0..LIGHT_KEYS.len() - 1 {
        let a = LIGHT_KEYS[i];
        let b = LIGHT_KEYS[i + 1];
        if t >= a.0 && t <= b.0 {
            let p = (t - a.0) / ((b.0 - a.0).max(0.0001));
            return a.1 + (b.1 - a.1) * p;
        }
    }
    1.0
}

pub(crate) fn star_visibility(t: f32) -> f32 {
    if t < 0.5 {
        0.0
    } else if t < 0.6 {
        (t - 0.5) / 0.1
    } else if t < 0.92 {
        1.0
    } else {
        ((1.0 - t) / 0.08).max(0.0)
    }
}

fn window_size(window_query: &Query<&Window, With<PrimaryWindow>>) -> (f32, f32) {
    window_query
        .single()
        .map(|window| (window.width(), window.height()))
        .unwrap_or((1920.0, 1080.0))
}

fn spawn_sky(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    let (width, height) = window_size(&window_query);

    commands.spawn((
        Sprite {
            image: asset_server.load("sky/sun.png"),
            custom_size: Some(Vec2::splat(80.0)),
            ..default()
        },
        Transform::from_xyz(-300.0, 200.0, layers::SKY + 0.1),
        Sun,
    ));

    commands.spawn((
        Sprite {
            image: asset_server.load("sky/moon.png"),
            custom_size: Some(Vec2::splat(64.0)),
            ..default()
        },
        Transform::from_xyz(-300.0, 200.0, layers::SKY + 0.2),
        Moon,
    ));

    // Звёзды хранят нормализованные координаты и пересчитываются при resize.
    for i in 0..50 {
        let x_frac = ((i as f32 * 37.0) % 1800.0) / 1800.0 - 0.5;
        let y_frac = 0.1 + ((i as f32 * 53.0) % 400.0) / 400.0 * 0.4;
        commands.spawn((
            Sprite::from_color(Color::srgba(1.0, 1.0, 1.0, 0.0), Vec2::splat(3.0)),
            Transform::from_xyz(x_frac * width, y_frac * height, layers::SKY),
            Star { x_frac, y_frac },
        ));
    }

    // Оверлей находится выше игрового мира, но ниже солнца, луны и облаков.
    commands.spawn((
        Sprite::from_color(
            Color::srgba(0.02, 0.02, 0.08, 0.0),
            Vec2::new(width * 2.0, height * 2.0),
        ),
        Transform::from_xyz(0.0, 0.0, layers::NIGHT_OVERLAY),
        NightOverlay,
    ));
}

fn spawn_clouds(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    let (width, height) = window_size(&window_query);

    let cloud_data = [
        ("sky/cloud1.png", -0.8, 0.6, 180.0, 120.0, 15.0),
        ("sky/cloud2.png", -0.3, 0.75, 220.0, 135.0, 10.0),
        ("sky/cloud3.png", 0.1, 0.55, 150.0, 100.0, 20.0),
        ("sky/cloud1.png", 0.5, 0.7, 250.0, 160.0, 12.0),
        ("sky/cloud2.png", 0.85, 0.65, 200.0, 125.0, 18.0),
    ];

    for (path, x_frac, y_frac, w, h, speed) in cloud_data {
        commands.spawn((
            Sprite {
                image: asset_server.load(path),
                custom_size: Some(Vec2::new(w, h)),
                color: Color::srgba(1.0, 1.0, 1.0, 0.75),
                ..default()
            },
            Transform::from_xyz(x_frac * width, (y_frac - 0.5) * height, layers::SKY + 0.3),
            Cloud {
                speed,
                width: w,
                x_frac,
                y_frac,
            },
        ));
    }
}

fn move_clouds(
    time: Res<Time>,
    camera_position: Res<CameraPosition>,
    config: Res<WorldConfig>,
    mut query: Query<(&mut Cloud, &mut Transform, &mut Sprite)>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    let Ok(window) = window_query.single() else {
        return;
    };
    let width = window.width().max(1.0);
    let height = window.height().max(1.0);

    let relative_height = camera_position.0.y - config.ground_y();
    let cloud_visibility = if biome::atmosphere_layer(relative_height)
        == biome::AtmosphereLayer::Underground
        || relative_height > 1200.0
    {
        0.0
    } else {
        1.0
    };

    for (mut cloud, mut transform, mut sprite) in &mut query {
        sprite.color.set_alpha(0.75 * cloud_visibility);
        // Медленное движение облаков и нормализованная скорость независимо от окна.
        cloud.x_frac += cloud.speed * time.delta_secs() * 0.35 / width;
        let margin = (cloud.width * 0.5 + 200.0) / width;
        let min_x = -0.5 - margin;
        let max_x = 0.5 + margin;

        if cloud.x_frac > max_x || cloud.x_frac < min_x {
            cloud.x_frac = min_x;
        }

        // Компенсируем движение камеры: облако остаётся в экранных координатах.
        transform.translation.x = cloud.x_frac * width + camera_position.0.x;
        transform.translation.y = (cloud.y_frac - 0.5) * height + camera_position.0.y;
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Параметры Bevy system.
fn update_sky(
    time: Res<Time>,
    camera_position: Res<CameraPosition>,
    config: Res<WorldConfig>,
    weather: Res<Weather>,
    biome_map: Res<BiomeMap>,
    mut day_phase: ResMut<DayPhase>,
    mut cycle: ResMut<DayNightCycle>,
    mut clear_color: ResMut<ClearColor>,
    mut sun_light: ResMut<SunLight>,
    mut sun_query: Query<(&mut Sprite, &mut Transform), (With<Sun>, Without<Moon>)>,
    mut moon_query: Query<(&mut Sprite, &mut Transform), (With<Moon>, Without<Sun>)>,
    mut star_query: Query<(&mut Sprite, &mut Star, &mut Transform), (Without<Sun>, Without<Moon>)>,
    mut overlay_query: Query<
        (&mut Sprite, &mut Transform),
        (
            With<NightOverlay>,
            Without<Star>,
            Without<Sun>,
            Without<Moon>,
            Without<Cloud>,
        ),
    >,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    cycle.timer.tick(time.delta());
    let t = cycle.timer.fraction();
    *day_phase = if t < 0.5 {
        DayPhase::Day
    } else {
        DayPhase::Night
    };

    let (width, height) = window_size(&window_query);

    let relative_height = camera_position.0.y - config.ground_y();
    let underground =
        biome::atmosphere_layer(relative_height) == biome::AtmosphereLayer::Underground;
    let sky_visibility = if underground { 0.0 } else { 1.0 };
    let sky_color = biome::atmosphere_color(relative_height, sample_sky(t));
    clear_color.0 = if underground {
        sky_color
    } else {
        weather.apply_to_color(sky_color)
    };

    let light = sample_light(t) * biome_map.current.light_multiplier();
    let star_vis = (star_visibility(t).max(biome::atmosphere_star_visibility(relative_height)))
        * sky_visibility;

    for (mut sprite, star, mut transform) in &mut star_query {
        sprite.color.set_alpha(star_vis);
        transform.translation.x = star.x_frac * width + camera_position.0.x;
        transform.translation.y = star.y_frac * height + camera_position.0.y;
    }

    let overlay_alpha = if underground {
        0.0
    } else {
        (1.0 - light) * 0.55 + (1.0 - weather.visibility_multiplier()) * 0.25
    };
    for (mut sprite, mut transform) in overlay_query.iter_mut() {
        sprite.color.set_alpha(overlay_alpha);
        sprite.custom_size = Some(Vec2::new(width * 2.0, height * 2.0));
        transform.translation.x = camera_position.0.x;
        transform.translation.y = camera_position.0.y;
    }

    let is_day = t < 0.5;
    let p = if is_day { t * 2.0 } else { (t - 0.5) * 2.0 };

    let base_y = height * 0.15;
    let arc_height = height * 0.25;
    let arc_x = -width * 0.4 + width * 0.8 * p;
    let arc_y = base_y + (p * PI).sin() * arc_height;

    sun_light.direction = Vec2::new(arc_x, arc_y).normalize_or_zero();
    if sun_light.direction == Vec2::ZERO {
        sun_light.direction = Vec2::Y;
    }
    sun_light.intensity = light;

    if let Ok((mut sprite, mut transform)) = sun_query.single_mut() {
        sprite
            .color
            .set_alpha(if is_day { sky_visibility } else { 0.0 });
        if is_day {
            transform.translation.x = arc_x + camera_position.0.x;
            transform.translation.y = arc_y + camera_position.0.y;
        } else {
            transform.translation.x = -width * 2.0 + camera_position.0.x;
            transform.translation.y = -height + camera_position.0.y;
        }
    }

    if let Ok((mut sprite, mut transform)) = moon_query.single_mut() {
        sprite
            .color
            .set_alpha(if !is_day { sky_visibility } else { 0.0 });
        if !is_day {
            transform.translation.x = arc_x + camera_position.0.x;
            transform.translation.y = arc_y + camera_position.0.y;
        } else {
            transform.translation.x = -width * 2.0 + camera_position.0.x;
            transform.translation.y = -height + camera_position.0.y;
        }
    }
}
