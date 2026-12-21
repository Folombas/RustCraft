use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use std::f32::consts::PI;

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(DayNightCycle {
            timer: Timer::from_seconds(80.0, TimerMode::Repeating),
        })
        .add_systems(Startup, (spawn_sky, spawn_clouds))
        .add_systems(Update, (update_sky, move_clouds));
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
struct Star;

#[derive(Component)]
struct Cloud {
    speed: f32,
    width: f32,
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

fn sample_sky(t: f32) -> Color {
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

fn sample_light(t: f32) -> f32 {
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

fn star_visibility(t: f32) -> f32 {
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

fn spawn_sky(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    // Солнце
    let sun_color = materials.add(ColorMaterial::from(Color::srgb(1.0, 0.85, 0.1)));
    commands.spawn((
        Mesh2d(meshes.add(Circle::new(40.0))),
        MeshMaterial2d(sun_color),
        Transform::from_xyz(-300.0, 200.0, 0.05),
        Sun,
    ));

    // Луна
    let moon_color = materials.add(ColorMaterial::from(Color::srgb(0.9, 0.9, 1.0)));
    commands.spawn((
        Mesh2d(meshes.add(Circle::new(30.0))),
        MeshMaterial2d(moon_color),
        Transform::from_xyz(-300.0, 200.0, 0.06),
        Moon,
    ));

    // Звёзды (50 штук)
    for i in 0..50 {
        let x = -900.0 + (i as f32 * 37.0) % 1800.0;
        let y = 100.0 + (i as f32 * 53.0) % 400.0;
        commands.spawn((
            Sprite::from_color(Color::srgba(1.0, 1.0, 1.0, 0.0), Vec2::splat(3.0)),
            Transform::from_xyz(x, y, 0.04),
            Star,
        ));
    }

    // Ночной оверлей (затемняет игровые объекты, но не небо)
    commands.spawn((
        Sprite::from_color(Color::srgba(0.02, 0.02, 0.08, 0.0), Vec2::new(5000.0, 5000.0)),
        Transform::from_xyz(0.0, 0.0, 0.2),
        NightOverlay,
    ));
}

fn spawn_clouds(mut commands: Commands, window_query: Query<&Window, With<PrimaryWindow>>) {
    let width = window_query.single().map(|w| w.width()).unwrap_or(1920.0);

    let cloud_data = [
        (-0.8, 0.6, 180.0, 40.0, 15.0),
        (-0.3, 0.75, 220.0, 50.0, 10.0),
        (0.1, 0.55, 150.0, 35.0, 20.0),
        (0.5, 0.7, 250.0, 45.0, 12.0),
        (0.85, 0.65, 200.0, 40.0, 18.0),
    ];

    for (x_frac, y_frac, w, h, speed) in cloud_data {
        let x = width * x_frac;
        let y = 200.0 + 150.0 * y_frac;
        commands.spawn((
            Sprite::from_color(Color::srgba(1.0, 1.0, 1.0, 0.75), Vec2::new(w, h)),
            Transform::from_xyz(x, y, 0.1),
            Cloud { speed, width: w },
        ));
    }
}

fn move_clouds(
    time: Res<Time>,
    mut query: Query<(&Cloud, &mut Transform)>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    let half_width = window_query.single().map(|w| w.width() / 2.0).unwrap_or(960.0);

    for (cloud, mut transform) in query.iter_mut() {
        transform.translation.x += cloud.speed * time.delta_secs();

        // Заворачиваем облако, когда оно уходит за правый край
        if transform.translation.x > half_width + 200.0 {
            transform.translation.x = -half_width - 200.0;
        }
    }
}

fn update_sky(
    time: Res<Time>,
    mut cycle: ResMut<DayNightCycle>,
    mut clear_color: ResMut<ClearColor>,
    mut sun_query: Query<&mut Transform, (With<Sun>, Without<Moon>)>,
    mut moon_query: Query<&mut Transform, (With<Moon>, Without<Sun>)>,
    mut star_query: Query<&mut Sprite, With<Star>>,
    mut overlay_query: Query<&mut Sprite, (With<NightOverlay>, Without<Star>)>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    cycle.timer.tick(time.delta());
    let t = cycle.timer.fraction();

    let width = window_query.single().map(|w| w.width()).unwrap_or(1920.0);
    let height = window_query.single().map(|w| w.height()).unwrap_or(1080.0);

    // Цвет неба
    clear_color.0 = sample_sky(t);

    // Освещённость и звёзды
    let light = sample_light(t);
    let star_vis = star_visibility(t);

    for mut sprite in star_query.iter_mut() {
        sprite.color.set_alpha(star_vis);
    }

    // Ночной оверлей: чем темнее, тем сильнее затемнение
    let overlay_alpha = (1.0 - light) * 0.55;
    for mut sprite in overlay_query.iter_mut() {
        sprite.color.set_alpha(overlay_alpha);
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
