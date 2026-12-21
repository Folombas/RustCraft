use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use std::f32::consts::PI;

use crate::layers;

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(DayNightCycle {
            timer: Timer::from_seconds(80.0, TimerMode::Repeating),
        })
        .add_systems(Startup, (spawn_sky, spawn_clouds))
        .add_systems(Update, (update_sky, move_clouds).chain());
    }
}

#[derive(Resource)]
struct DayNightCycle {
    timer: Timer,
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
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    let (width, height) = window_size(&window_query);

    // Солнце
    let sun_color = materials.add(ColorMaterial::from(Color::srgb(1.0, 0.85, 0.1)));
    commands.spawn((
        Mesh2d(meshes.add(Circle::new(40.0))),
        MeshMaterial2d(sun_color),
        Transform::from_xyz(-300.0, 200.0, layers::SKY + 0.1),
        Sun,
    ));

    // Луна
    let moon_color = materials.add(ColorMaterial::from(Color::srgb(0.9, 0.9, 1.0)));
    commands.spawn((
        Mesh2d(meshes.add(Circle::new(30.0))),
        MeshMaterial2d(moon_color),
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

fn spawn_clouds(mut commands: Commands, window_query: Query<&Window, With<PrimaryWindow>>) {
    let (width, height) = window_size(&window_query);

    let cloud_data = [
        (-0.8, 0.6, 180.0, 40.0, 15.0),
        (-0.3, 0.75, 220.0, 50.0, 10.0),
        (0.1, 0.55, 150.0, 35.0, 20.0),
        (0.5, 0.7, 250.0, 45.0, 12.0),
        (0.85, 0.65, 200.0, 40.0, 18.0),
    ];

    for (x_frac, y_frac, w, h, speed) in cloud_data {
        commands.spawn((
            Sprite::from_color(Color::srgba(1.0, 1.0, 1.0, 0.75), Vec2::new(w, h)),
            Transform::from_xyz(x_frac * width, y_frac * height, layers::SKY + 0.3),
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
    mut query: Query<(&mut Cloud, &mut Transform)>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    let Ok(window) = window_query.single() else {
        return;
    };
    let width = window.width().max(1.0);
    let height = window.height().max(1.0);

    for (mut cloud, mut transform) in &mut query {
        // Нормализованная скорость не зависит от размера окна.
        cloud.x_frac += cloud.speed * time.delta_secs() / width;
        let margin = (cloud.width * 0.5 + 200.0) / width;
        let min_x = -0.5 - margin;
        let max_x = 0.5 + margin;

        if cloud.x_frac > max_x {
            cloud.x_frac = min_x;
        } else if cloud.x_frac < min_x {
            // При resize облако не должно надолго оставаться за экраном.
            cloud.x_frac = min_x;
        }

        transform.translation.x = cloud.x_frac * width;
        transform.translation.y = cloud.y_frac * height;
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Параметры Bevy system.
fn update_sky(
    time: Res<Time>,
    mut cycle: ResMut<DayNightCycle>,
    mut clear_color: ResMut<ClearColor>,
    mut sun_query: Query<&mut Transform, (With<Sun>, Without<Moon>)>,
    mut moon_query: Query<&mut Transform, (With<Moon>, Without<Sun>)>,
    mut star_query: Query<(&mut Sprite, &mut Star, &mut Transform), (Without<Sun>, Without<Moon>)>,
    mut overlay_query: Query<&mut Sprite, (With<NightOverlay>, Without<Star>)>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    cycle.timer.tick(time.delta());
    let t = cycle.timer.fraction();

    let (width, height) = window_size(&window_query);

    // Цвет неба
    clear_color.0 = sample_sky(t);

    // Освещённость, звёзды и их позиции относительно текущего окна
    let light = sample_light(t);
    let star_vis = star_visibility(t);

    for (mut sprite, star, mut transform) in &mut star_query {
        sprite.color.set_alpha(star_vis);
        transform.translation.x = star.x_frac * width;
        transform.translation.y = star.y_frac * height;
    }

    // Ночной оверлей: затемняет мир, но не небесные объекты и UI.
    let overlay_alpha = (1.0 - light) * 0.55;
    for mut sprite in overlay_query.iter_mut() {
        sprite.color.set_alpha(overlay_alpha);
        sprite.custom_size = Some(Vec2::new(width * 2.0, height * 2.0));
    }

    // Движение солнца и луны по дуге
    let is_day = t < 0.5;
    let p = if is_day { t * 2.0 } else { (t - 0.5) * 2.0 };

    // Дуга в верхней части экрана
    let base_y = height * 0.35;
    let arc_height = height * 0.35;
    let arc_x = -width * 0.6 + width * 1.2 * p;
    let arc_y = base_y + (p * PI).sin() * arc_height;

    if let Ok(mut transform) = sun_query.single_mut() {
        if is_day {
            transform.translation.x = arc_x;
            transform.translation.y = arc_y;
        } else {
            transform.translation.x = -width * 2.0;
            transform.translation.y = -height;
        }
    }

    if let Ok(mut transform) = moon_query.single_mut() {
        if !is_day {
            transform.translation.x = arc_x;
            transform.translation.y = arc_y;
        } else {
            transform.translation.x = -width * 2.0;
            transform.translation.y = -height;
        }
    }
}
