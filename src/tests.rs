use avian2d::math::RVec2;
use avian2d::prelude::{ShapeHitData, ShapeHits};
use bevy::prelude::*;

use crate::config::WorldConfig;
use crate::layers;
use crate::player::{Player, cleanup_player, has_ground_contact};
use crate::sky::{sample_light, sample_sky, star_visibility};
use crate::world::{LevelRoot, SimpleRng, cleanup_world};

fn assert_close(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 0.0001,
        "expected {expected}, got {actual}"
    );
}

fn assert_color_close(actual: Color, expected: Color) {
    let actual = actual.to_srgba();
    let expected = expected.to_srgba();
    assert_close(actual.red, expected.red);
    assert_close(actual.green, expected.green);
    assert_close(actual.blue, expected.blue);
    assert_close(actual.alpha, expected.alpha);
}

fn shape_hit(normal2: Vec2) -> ShapeHitData {
    ShapeHitData {
        entity: Entity::PLACEHOLDER,
        distance: 0.0,
        point1: RVec2::ZERO,
        point2: RVec2::ZERO,
        normal1: Vec2::Y,
        normal2,
    }
}

#[test]
fn rng_is_deterministic_for_the_same_seed() {
    let mut left = SimpleRng::new(12345);
    let mut right = SimpleRng::new(12345);

    for _ in 0..64 {
        assert_eq!(left.next_u64(), right.next_u64());
    }
}

#[test]
fn rng_covers_the_full_requested_range() {
    let mut rng = SimpleRng::new(42);
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;

    for _ in 0..4096 {
        let value = rng.range(80.0, 140.0);
        assert!((80.0..=140.0).contains(&value));
        min = min.min(value);
        max = max.max(value);
    }

    // Старая ошибка нормализации заканчивалась примерно на 110.
    assert!(min < 85.0, "minimum was {min}");
    assert!(max > 135.0, "maximum was {max}");
}

#[test]
fn default_world_coordinates_are_centered() {
    let config = WorldConfig::default();

    assert_eq!(config.world_size(), Vec2::new(1280.0, 800.0));
    assert_eq!(config.half_width(), 640.0);
    assert_eq!(config.tile_center(0, 0), Vec2::new(-624.0, -384.0));
    assert_eq!(config.tile_center(39, 24), Vec2::new(624.0, 384.0));
}

#[test]
fn custom_world_size_updates_coordinates_and_walls() {
    let config = WorldConfig {
        map_width: 20,
        map_height: 15,
        ..Default::default()
    };

    assert_eq!(config.world_size(), Vec2::new(640.0, 480.0));
    assert_eq!(config.half_width(), 320.0);
    assert_eq!(config.tile_center(0, 0), Vec2::new(-304.0, -224.0));
    assert_eq!(config.tile_center(19, 14), Vec2::new(304.0, 224.0));
}

#[test]
fn sky_keyframes_and_interpolation_are_correct() {
    assert_color_close(sample_sky(0.0), Color::srgb(1.0, 140.0 / 255.0, 0.0));
    assert_color_close(
        sample_sky(0.1),
        Color::srgb(135.0 / 255.0, 206.0 / 255.0, 235.0 / 255.0),
    );
    assert_color_close(
        sample_sky(0.45),
        Color::srgb(195.0 / 255.0, 163.0 / 255.0, 142.5 / 255.0),
    );
    assert_color_close(sample_sky(1.0), sample_sky(0.0));
}

#[test]
fn light_and_star_visibility_respect_cycle_boundaries() {
    assert_close(sample_light(0.0), 0.35);
    assert_close(sample_light(0.1), 1.0);
    assert_close(sample_light(0.55), 0.18125);
    assert_close(sample_light(0.66), 0.0);
    assert_close(sample_light(1.0), 0.35);

    for (time, expected) in [
        (0.0, 0.0),
        (0.5, 0.0),
        (0.55, 0.5),
        (0.6, 1.0),
        (0.92, 1.0),
        (1.0, 0.0),
    ] {
        assert_close(star_visibility(time), expected);
    }
}

#[test]
fn render_layers_keep_gameplay_below_overlay_and_sky_above_it() {
    const {
        assert!(layers::TILEMAP < layers::NIGHT_OVERLAY);
        assert!(layers::STATIC_PLATFORM < layers::NIGHT_OVERLAY);
        assert!(layers::MOVING_PLATFORM < layers::NIGHT_OVERLAY);
        assert!(layers::PLAYER + 0.3 < layers::NIGHT_OVERLAY);
        assert!(layers::NIGHT_OVERLAY < layers::SKY);
    }
}

#[test]
fn ground_contact_uses_the_cast_surface_normal() {
    let floor = ShapeHits(vec![shape_hit(Vec2::NEG_Y)]);
    let ceiling = ShapeHits(vec![shape_hit(Vec2::Y)]);
    let wall = ShapeHits(vec![shape_hit(Vec2::X)]);

    assert!(has_ground_contact(&floor));
    assert!(!has_ground_contact(&ceiling));
    assert!(!has_ground_contact(&wall));
}

#[test]
fn world_cleanup_despawns_the_entire_level_hierarchy() {
    let mut world = World::new();
    let root = world.spawn((LevelRoot, Transform::default())).id();
    let child = world.spawn(ChildOf(root)).id();
    let grandchild = world.spawn(ChildOf(child)).id();
    let mut schedule = Schedule::default();
    schedule.add_systems(cleanup_world);

    schedule.run(&mut world);

    assert!(world.get_entity(root).is_err());
    assert!(world.get_entity(child).is_err());
    assert!(world.get_entity(grandchild).is_err());
}

#[test]
fn player_cleanup_despawns_visual_children() {
    let mut world = World::new();
    let root = world
        .spawn(Player {
            speed: 250.0,
            jump_force: 480.0,
            facing: 1.0,
        })
        .id();
    let visual = world.spawn(ChildOf(root)).id();
    let eye = world.spawn(ChildOf(visual)).id();
    let mut schedule = Schedule::default();
    schedule.add_systems(cleanup_player);

    schedule.run(&mut world);

    assert!(world.get_entity(root).is_err());
    assert!(world.get_entity(visual).is_err());
    assert!(world.get_entity(eye).is_err());
}
