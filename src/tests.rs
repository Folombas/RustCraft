use avian2d::math::RVec2;
use avian2d::prelude::{ShapeHitData, ShapeHits};
use bevy::prelude::*;

use crate::achievements::{AchievementId, Achievements};
use crate::animation::next_animation_frame;
use crate::audio::AudioSettings;
use crate::background::{mountain_base_position, parallax_position};
use crate::biome::{
    AtmosphereLayer, TerrainBiome, atmosphere_layer, atmosphere_star_visibility, terrain_biome,
};
use crate::biomes::{Biome, BiomeMap};
use crate::camera::{camera_frame_offset, clamp_camera_position};
use crate::cider::{BREW_DURATION_SECONDS, BrewingState, try_start_brew};
use crate::config::WorldConfig;
use crate::energy::{
    Buff, Energy, EnergyConfig, EnergyEvent, FoodKind, apply_energy_event, energy_penalty,
    lose_resources_on_sleep,
};
use crate::farm::{CARROT_GROW_SECONDS, CarrotPlant, farm_plot_specs, in_harvest_range};
use crate::fishing::{
    BaitRegistry, FishRarity, FishRegistry, FishingConditions, FishingConfig, FishingMinigame,
    FishingMinigameState, FishingSkill, MinigameResult, choose_fish, species_available,
    tick_reeling,
};
use crate::game_ui::{backpack_summary, inventory_summary, map_marker_position};
use crate::harvest::{
    ChoppableTree, HarvestNode, HarvestNodeKind, HarvestTarget, HarvestTargetKind, TreeHit,
    in_tool_range, select_harvest_target,
};
use crate::horse::{Horse, HorseFood, HorseState};
use crate::inventory::{BaitKind, FishSpeciesId, Hotbar, Inventory, ItemKind, SortMode, Tool};
use crate::layers;
use crate::menu::AppState;
use crate::movement::Mover;
use crate::orchard::in_collection_range;
use crate::pause_menu::pause_target;
use crate::pet::{PET_TAMING_CARROTS, Pet};
use crate::player::{Player, cleanup_player, has_ground_contact};
use crate::progression::{Experience, progression_bonuses};
use crate::season::{
    DayPhase, Season, SeasonClock, Weather, WeatherClock, advance_season_clock,
    advance_weather_clock,
};
use crate::sky::{DAY_CYCLE_SECONDS, sample_light, sample_sky, star_visibility};
use crate::swamp_enemies::{FrogState, MermaidState, frog_next_state, mermaid_next_state};
use crate::terrain::{
    CAVE_ENTRANCE_X, MAX_TERRAIN_SLOPE, SimpleRng, heightfield_heights, in_cave_entrance,
    terrain_height, terrain_segments,
};
use crate::vertical_farm::{
    Crop, CropKind, GrowthStage, PlotSupport, WaterLevel, growth_multiplier,
};
use crate::vodyanoy_boss::{BossPhase, boss_attack_interval, boss_phase_for_health};
use crate::world::{LevelRoot, cleanup_world};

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

    assert_eq!(config.world_size(), Vec2::new(7680.0, 4800.0));
    assert_eq!(config.half_width(), 3840.0);
    assert_eq!(config.ground_y(), -608.0);
    assert_eq!(config.player_spawn, Vec2::new(0.0, -562.0));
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
}

#[test]
fn cider_recipe_consumes_exactly_three_apples() {
    let mut inventory = Inventory {
        apples: 2,
        carrots: 0,
        cider: 0,
        ..Default::default()
    };
    assert!(!inventory.consume_cider_ingredients());
    assert_eq!(inventory.apples, 2);

    inventory.collect_apple();
    assert!(inventory.can_brew_cider());
    assert!(inventory.consume_cider_ingredients());
    assert_eq!(inventory.apples, 0);
    inventory.add_cider();
    assert_eq!(inventory.cider, 1);
}

#[test]
fn brewing_requires_a_station_and_consumes_ingredients_once() {
    let mut inventory = Inventory {
        apples: 3,
        carrots: 0,
        cider: 0,
        ..Default::default()
    };
    let mut brewing = BrewingState::default();
    assert!(try_start_brew(&mut inventory, &mut brewing, false).is_err());
    assert_eq!(inventory.apples, 3);
    assert!(try_start_brew(&mut inventory, &mut brewing, true).is_ok());
    assert_eq!(inventory.apples, 0);
    assert!(brewing.is_active());
    assert!(try_start_brew(&mut inventory, &mut brewing, true).is_err());
}

#[test]
fn brewing_finishes_after_six_seconds() {
    let mut inventory = Inventory {
        apples: 3,
        carrots: 0,
        cider: 0,
        ..Default::default()
    };
    let mut brewing = BrewingState::default();
    assert!(try_start_brew(&mut inventory, &mut brewing, true).is_ok());
    assert!(!brewing.tick(1.0));
    assert!(brewing.tick(BREW_DURATION_SECONDS));
    assert!(!brewing.is_active());
}

#[test]
fn apple_collection_uses_a_forgiving_radius() {
    assert!(in_collection_range(Vec2::ZERO, Vec2::new(59.0, 0.0)));
    assert!(!in_collection_range(Vec2::ZERO, Vec2::new(61.0, 0.0)));
}

#[test]
fn terrain_is_continuous_and_never_exceeds_thirty_percent_slope() {
    let config = WorldConfig::default();
    let segments = terrain_segments(&config);
    assert!(segments.len() > 100);

    for segment in segments {
        assert!(segment.delta().x > 0.0);
        assert!(
            segment.slope() <= MAX_TERRAIN_SLOPE + 0.0001,
            "too steep segment: {:?}",
            segment
        );
    }

    assert_close(terrain_height(&config, 0.0), config.ground_y());
    assert!(terrain_height(&config, 3000.0) > config.ground_y());
}

#[test]
fn heightfield_preserves_range_endpoints_and_slope_limit() {
    let config = WorldConfig::default();
    let min_x = -820.0;
    let max_x = 3840.0;
    let heights = heightfield_heights(&config, min_x, max_x);
    assert!(heights.len() > 100);
    assert_close(heights[0], terrain_height(&config, min_x));
    assert_close(*heights.last().unwrap(), terrain_height(&config, max_x));

    let width = max_x - min_x;
    let step = width / (heights.len() - 1) as f32;
    for pair in heights.windows(2) {
        assert!((pair[1] - pair[0]).abs() / step <= MAX_TERRAIN_SLOPE + 0.0001);
    }
}

#[test]
fn cave_entrance_is_inside_the_flat_spawn_area() {
    assert!(in_cave_entrance(CAVE_ENTRANCE_X));
    assert!(!in_cave_entrance(0.0));
    assert_close(
        terrain_height(&WorldConfig::default(), CAVE_ENTRANCE_X),
        -608.0,
    );
}

#[test]
fn startup_camera_places_surface_at_forty_percent_from_bottom() {
    let config = WorldConfig::default();
    let viewport_height = 1440.0;
    let camera_y = config.player_spawn.y + camera_frame_offset(viewport_height);
    let surface_from_bottom =
        (config.ground_y() - (camera_y - viewport_height / 2.0)) / viewport_height;
    assert_close(surface_from_bottom, 0.4);
}

#[test]
fn camera_clamp_accounts_for_viewport_and_world_bounds() {
    let world = Vec2::new(2560.0, 800.0);
    let viewport = Vec2::new(800.0, 600.0);

    assert_eq!(
        clamp_camera_position(Vec2::new(9999.0, 9999.0), viewport, world),
        Vec2::new(880.0, 100.0)
    );
    assert_eq!(
        clamp_camera_position(Vec2::new(-9999.0, -9999.0), viewport, world),
        Vec2::new(-880.0, -100.0)
    );
    assert_eq!(
        clamp_camera_position(Vec2::new(100.0, 100.0), Vec2::new(3000.0, 1200.0), world,),
        Vec2::ZERO
    );
}

#[test]
fn parallax_layers_have_independent_motion_rates() {
    let camera = Vec2::new(100.0, 200.0);
    let far = parallax_position(Vec2::ZERO, camera, 0.05);
    let near = parallax_position(Vec2::ZERO, camera, 0.15);

    assert_close(far.x, 95.0);
    assert_close(near.x, 85.0);
    assert_close(far.y, 190.0);
    assert_close(near.y, 170.0);
    assert_eq!(parallax_position(Vec2::ZERO, camera, 1.0), Vec2::ZERO);
}

#[test]
fn mountain_horizon_is_anchored_to_the_world_surface() {
    let surface_y = -608.0;
    let base = mountain_base_position(0.0, 470.0, surface_y);
    assert_close(base.y - 470.0 / 2.0, surface_y - 30.0);
}

#[test]
fn biomes_and_atmosphere_layers_follow_altitude() {
    assert_eq!(terrain_biome(0.0), TerrainBiome::Meadow);
    assert_eq!(terrain_biome(150.0), TerrainBiome::Forest);
    assert_eq!(terrain_biome(300.0), TerrainBiome::Alpine);
    assert_eq!(terrain_biome(450.0), TerrainBiome::Snow);

    assert_eq!(atmosphere_layer(-100.0), AtmosphereLayer::Underground);
    assert_eq!(atmosphere_layer(0.0), AtmosphereLayer::Troposphere);
    assert_eq!(atmosphere_layer(700.0), AtmosphereLayer::Stratosphere);
    assert_eq!(atmosphere_layer(1300.0), AtmosphereLayer::Mesosphere);
    assert_eq!(atmosphere_layer(1900.0), AtmosphereLayer::Thermosphere);
    assert_eq!(atmosphere_layer(2300.0), AtmosphereLayer::Exosphere);
    assert_eq!(atmosphere_layer(2700.0), AtmosphereLayer::Orbit);
    assert_close(atmosphere_star_visibility(1800.0), 1.0);
}

#[test]
fn day_cycle_is_intentionally_slow() {
    assert_close(DAY_CYCLE_SECONDS, 1440.0);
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
        assert!(layers::MOUNTAINS_FAR < layers::MOUNTAINS_NEAR);
        assert!(layers::MOUNTAINS_NEAR < layers::UNDERGROUND);
        assert!(layers::UNDERGROUND < layers::CAVE);
        assert!(layers::CAVE < layers::RIVER);
        assert!(layers::RIVER < layers::TILEMAP);
        assert!(layers::TILEMAP < layers::BIOME_DECOR);
        assert!(layers::BIOME_DECOR < layers::SHADOW);
        assert!(layers::TILEMAP < layers::SHADOW);
        assert!(layers::SHADOW < layers::STATION);
        assert!(layers::STATION < layers::TREE);
        assert!(layers::TREE < layers::FARM);
        assert!(layers::FARM < layers::APPLE);
        assert!(layers::APPLE < layers::CARROT);
        assert!(layers::CARROT < layers::PET);
        assert!(layers::PET < layers::ROBOT);
        assert!(layers::ROBOT < layers::PLAYER);
        assert!(layers::PLAYER < layers::SATELLITE);
        assert!(layers::SATELLITE < layers::NIGHT_OVERLAY);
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

#[test]
fn rabbit_animation_wraps_through_all_frames() {
    assert_eq!(next_animation_frame(0, 6), 1);
    assert_eq!(next_animation_frame(5, 6), 0);
    assert_eq!(next_animation_frame(9, 10), 0);
}

#[test]
fn carrots_grow_then_can_be_harvested_and_regrown() {
    let mut plant = CarrotPlant::new(0.0);
    assert!(!plant.harvest());

    plant.tick(CARROT_GROW_SECONDS);
    assert!(plant.ripe);
    assert!(plant.harvest());
    assert!(!plant.ripe);
    assert_eq!(plant.growth, 0.0);
    assert!(!plant.harvest());

    plant.tick(CARROT_GROW_SECONDS * 0.5);
    assert!(!plant.ripe);
    plant.tick(CARROT_GROW_SECONDS * 0.5);
    assert!(plant.ripe);
}

#[test]
fn carrot_collection_uses_a_forgiving_radius() {
    assert!(in_harvest_range(Vec2::ZERO, Vec2::new(69.0, 0.0)));
    assert!(!in_harvest_range(Vec2::ZERO, Vec2::new(71.0, 0.0)));
}

#[test]
fn farm_has_several_plots_with_multiple_plants() {
    let specs = farm_plot_specs(&WorldConfig::default());
    assert_eq!(specs.len(), 3);
    assert!(specs.iter().all(|spec| spec.plants == 4));
    assert!(specs.iter().all(|spec| spec.width >= 150.0));
}

#[test]
fn inventory_and_backpack_include_carrots() {
    let mut inventory = Inventory::default();
    inventory.collect_apple();
    inventory.collect_carrot();
    inventory.collect_carrot();
    inventory.add_cider();

    assert_eq!(inventory.total_items(), 4);
    assert_eq!(inventory.used_slots(), 3);
    assert!(inventory_summary(&inventory).contains("Морковь: 2"));
    assert!(backpack_summary(&inventory).contains("Всего находок: 4"));
}

#[test]
fn map_marker_follows_player_and_stays_inside_map() {
    let config = WorldConfig::default();
    let center = map_marker_position(Vec2::ZERO, &config);
    assert_close(center.x, 308.0);
    assert_close(center.y, 140.0);

    let spawn = map_marker_position(config.player_spawn, &config);
    assert!(spawn.y > center.y);
    assert_eq!(
        map_marker_position(Vec2::new(99999.0, 99999.0), &config),
        Vec2::new(616.0, 0.0)
    );
}

#[test]
fn pet_is_tamed_by_three_feedings_and_needs_food_to_follow() {
    let mut pet = Pet::default();
    assert!(!pet.can_follow());

    for expected_trust in 1..=PET_TAMING_CARROTS {
        pet.feed();
        assert_eq!(pet.trust, expected_trust);
    }
    assert!(pet.tamed);
    assert!(pet.can_follow());

    pet.tick(200.0);
    assert_eq!(pet.fullness, 0.0);
    assert!(!pet.can_follow());
    assert!(pet.can_feed());

    pet.feed();
    assert!(pet.fullness > 0.0);
    assert!(pet.can_follow());
}

#[test]
fn inventory_consumes_carrot_only_when_it_exists() {
    let mut inventory = Inventory::default();
    assert!(!inventory.consume_carrot());

    inventory.collect_carrot();
    inventory.collect_carrot();
    assert!(inventory.consume_carrot());
    assert_eq!(inventory.carrots, 1);
    assert!(inventory.consume_carrot());
    assert!(!inventory.consume_carrot());
}

#[test]
fn tree_falls_after_exactly_three_hits() {
    let mut tree = ChoppableTree::new();
    assert_eq!(tree.hit(), TreeHit::Damaged);
    assert_eq!(tree.hit(), TreeHit::Damaged);
    assert_eq!(tree.hit(), TreeHit::Felled);
    assert!(tree.falling);
    assert_eq!(tree.hp, 0);
    assert_eq!(tree.hit(), TreeHit::Ignored);
}

#[test]
fn stone_nodes_require_pickaxe_but_loose_resources_do_not() {
    let mut stone = HarvestNode::new(HarvestNodeKind::Stone);
    assert!(!stone.can_use(Tool::Hands));
    assert!(!stone.can_use(Tool::Axe));
    assert!(stone.can_use(Tool::Pickaxe));
    assert!(!stone.hit());
    assert!(!stone.hit());
    assert!(stone.hit());

    let loose = HarvestNode::new(HarvestNodeKind::LooseStone);
    assert!(loose.can_use(Tool::Hands));
    assert!(!loose.can_use(Tool::Axe));
    assert!(!loose.can_use(Tool::Pickaxe));
    assert_eq!(loose.reward, 2);

    let stick = HarvestNode::new(HarvestNodeKind::Stick);
    assert!(stick.can_use(Tool::Hands));
    assert!(!stick.can_use(Tool::Axe));
}

#[test]
fn tool_crafting_consumes_resources_only_once() {
    let mut inventory = Inventory::default();
    inventory.collect_sticks(6);
    inventory.collect_stone(6);

    assert!(inventory.craft_axe());
    assert!(inventory.has_axe);
    assert_eq!(inventory.sticks, 3);
    assert_eq!(inventory.stone, 4);
    assert!(!inventory.craft_axe());

    assert!(inventory.craft_pickaxe());
    assert!(inventory.has_pickaxe);
    assert_eq!(inventory.sticks, 1);
    assert_eq!(inventory.stone, 1);
    assert!(!inventory.craft_pickaxe());
}

#[test]
fn tool_range_checks_distance_and_facing() {
    assert!(in_tool_range(Vec2::ZERO, 1.0, Vec2::new(100.0, 0.0)));
    assert!(!in_tool_range(Vec2::ZERO, 1.0, Vec2::new(-100.0, 0.0)));
    assert!(!in_tool_range(Vec2::ZERO, 1.0, Vec2::new(200.0, 0.0)));
    assert!(in_tool_range(Vec2::ZERO, -1.0, Vec2::new(-100.0, 0.0)));
}

#[test]
fn harvesting_rewards_are_included_in_inventory_totals() {
    let mut inventory = Inventory::default();
    inventory.collect_wood(4);
    inventory.collect_sticks(6);
    inventory.collect_stone(4);

    assert_eq!(inventory.wood, 4);
    assert_eq!(inventory.sticks, 6);
    assert_eq!(inventory.stone, 4);
    assert_eq!(inventory.total_items(), 14);
    assert_eq!(inventory.used_slots(), 3);
    assert!(inventory_summary(&inventory).contains("Древесина: 4"));
    assert!(inventory_summary(&inventory).contains("Палки: 6"));
}

#[test]
fn harvesting_prefers_a_usable_target_over_a_closer_blocked_one() {
    let blocked_rock = HarvestTarget {
        kind: HarvestTargetKind::Node,
        entity: Entity::PLACEHOLDER,
        distance: 20.0,
        usable: false,
    };
    let loose_stone = HarvestTarget {
        kind: HarvestTargetKind::Node,
        entity: Entity::PLACEHOLDER,
        distance: 80.0,
        usable: true,
    };

    let selected = select_harvest_target(&[blocked_rock, loose_stone]).unwrap();
    assert!(selected.usable);
    assert_close(selected.distance, 80.0);
}

#[test]
fn harvesting_falls_back_to_the_nearest_target_for_a_hint() {
    let far_tree = HarvestTarget {
        kind: HarvestTargetKind::Tree,
        entity: Entity::PLACEHOLDER,
        distance: 100.0,
        usable: false,
    };
    let near_rock = HarvestTarget {
        kind: HarvestTargetKind::Node,
        entity: Entity::PLACEHOLDER,
        distance: 30.0,
        usable: false,
    };

    let selected = select_harvest_target(&[far_tree, near_rock]).unwrap();
    assert_eq!(selected.kind, HarvestTargetKind::Node);
    assert!(!selected.usable);
    assert!(select_harvest_target(&[]).is_none());
}

#[test]
fn energy_spending_restoration_and_penalties_are_bounded() {
    let mut energy = Energy::new(50.0, 100.0);
    assert!(energy.spend(20.0));
    assert_close(energy.current, 30.0);
    assert!(!energy.spend(40.0));
    assert_close(energy.current, 30.0);

    energy.drain(100.0);
    assert!(energy.is_depleted());
    let (speed, jump) = energy_penalty(energy.fraction());
    assert_close(speed, 0.35);
    assert_close(jump, 0.55);

    let mover = Mover {
        energy_speed_multiplier: speed,
        energy_jump_multiplier: jump,
        ..Default::default()
    };
    assert_close(mover.effective_speed(250.0), 87.5);
    assert_close(mover.effective_jump_force(480.0), 264.0);

    energy.restore(200.0);
    assert_close(energy.current, 100.0);
    assert_close(energy.fraction(), 1.0);
}

#[test]
fn food_events_consume_items_and_restore_energy() {
    let config = EnergyConfig::default();
    let mut inventory = Inventory {
        apples: 1,
        ..Default::default()
    };
    let mut energy = Energy::new(20.0, 100.0);

    assert!(apply_energy_event(
        &mut energy,
        &mut inventory,
        &config,
        EnergyEvent::Eat(FoodKind::Apple),
    ));
    assert_eq!(inventory.apples, 0);
    assert_close(energy.current, 32.0);
    assert!(!apply_energy_event(
        &mut energy,
        &mut inventory,
        &config,
        EnergyEvent::Eat(FoodKind::Apple),
    ));
    assert_close(energy.current, 32.0);
}

#[test]
fn sleep_restores_energy_but_loses_a_quarter_of_resources() {
    let config = EnergyConfig::default();
    let mut inventory = Inventory {
        apples: 4,
        wood: 8,
        stone: 4,
        ..Default::default()
    };
    let mut energy = Energy::new(10.0, 100.0);

    assert!(apply_energy_event(
        &mut energy,
        &mut inventory,
        &config,
        EnergyEvent::Sleep,
    ));
    assert_close(energy.current, 100.0);
    assert_eq!(inventory.apples, 3);
    assert_eq!(inventory.wood, 6);
    assert_eq!(inventory.stone, 3);

    inventory.wood = 8;
    lose_resources_on_sleep(&mut inventory);
    assert_eq!(inventory.wood, 6);
}

#[test]
fn buff_expires_and_restores_default_modifiers() {
    let mut buff = Buff::new(1.25, 1.10, 20.0, 1.0);
    let energy = Energy::new(50.0, 100.0);
    assert_close(energy.fraction_with_buff(&buff), 50.0 / 120.0);

    buff.tick(0.5);
    assert_close(buff.remaining_seconds, 0.5);
    buff.tick(0.5);
    assert_eq!(buff, Buff::default());
    assert_close(energy.fraction_with_buff(&buff), 0.5);
}

#[test]
fn season_clock_changes_after_the_configured_days() {
    let mut clock = SeasonClock {
        elapsed_seconds: 0.0,
        seconds_per_day: 10.0,
        days_per_season: 2,
    };
    let mut season = Season::Spring;
    assert!(!advance_season_clock(&mut clock, &mut season, 19.0));
    assert_eq!(season, Season::Spring);
    assert!(advance_season_clock(&mut clock, &mut season, 1.0));
    assert_eq!(season, Season::Summer);
    assert_close(clock.elapsed_seconds, 0.0);
}

#[test]
fn weather_cycles_and_reduces_visibility() {
    let mut clock = WeatherClock {
        elapsed_seconds: 0.0,
        seconds_between_changes: 10.0,
    };
    let mut weather = Weather::Clear;
    assert!(advance_weather_clock(&mut clock, &mut weather, 10.0));
    assert_eq!(weather, Weather::Rain);
    assert!(advance_weather_clock(&mut clock, &mut weather, 10.0));
    assert_eq!(weather, Weather::Storm);
    assert!(advance_weather_clock(&mut clock, &mut weather, 10.0));
    assert_eq!(weather, Weather::Fog);
    assert!(weather.visibility_multiplier() < Weather::Rain.visibility_multiplier());
}

#[test]
fn season_physics_changes_traction_jump_and_wind() {
    let winter = Season::Winter.physics();
    let spring = Season::Spring.physics();
    let autumn = Season::Autumn.physics();
    assert!(winter.traction < spring.traction);
    assert!(spring.jump_multiplier > winter.jump_multiplier);
    assert!(autumn.wind_force > 0.0);

    let mover = Mover {
        season_speed_multiplier: winter.speed_multiplier,
        season_jump_multiplier: winter.jump_multiplier,
        traction: winter.traction,
        ..Default::default()
    };
    assert_close(mover.effective_speed(250.0), 225.0);
    assert_close(mover.traction, 2.0);
}

#[test]
fn crops_grow_through_stages_and_require_water_and_support() {
    let mut crop = Crop::new_kind(CropKind::Grape, 0.0);
    assert_eq!(crop.stage, GrowthStage::Seed);
    crop.tick(7.0);
    assert_eq!(crop.stage, GrowthStage::Sprout);
    crop.tick(7.0);
    assert_eq!(crop.stage, GrowthStage::Growing);
    crop.tick(6.0);
    assert!(crop.ripe);
    assert_eq!(crop.stage, GrowthStage::Ripe);
    assert!(crop.harvest());
    assert_eq!(crop.stage, GrowthStage::Seed);
    assert!(!crop.harvest());

    let mut water = WaterLevel::default();
    water.drain(100.0);
    assert_close(
        growth_multiplier(Season::Spring, Weather::Clear, PlotSupport::Ground, &water),
        0.0,
    );
    water.add(100.0);
    assert_close(
        growth_multiplier(Season::Winter, Weather::Clear, PlotSupport::Ground, &water),
        0.0,
    );
    assert!(growth_multiplier(Season::Winter, Weather::Clear, PlotSupport::Cave, &water) > 0.0);
    assert!(
        growth_multiplier(Season::Spring, Weather::Clear, PlotSupport::Ground, &water)
            > growth_multiplier(Season::Autumn, Weather::Clear, PlotSupport::Ground, &water)
    );
}

#[test]
fn grapes_are_included_in_inventory_totals() {
    let mut inventory = Inventory::default();
    inventory.collect_grapes();
    assert_eq!(inventory.total_items(), 1);
    assert_eq!(inventory.used_slots(), 1);
    assert!(inventory_summary(&inventory).contains("Виноград: 1"));
}

#[test]
fn pause_target_supports_escape_and_enter_only_in_pause() {
    assert_eq!(
        pause_target(AppState::Playing, true, false),
        Some(AppState::Paused)
    );
    assert_eq!(
        pause_target(AppState::Paused, true, false),
        Some(AppState::Playing)
    );
    assert_eq!(pause_target(AppState::Playing, false, true), None);
    assert_eq!(
        pause_target(AppState::Paused, false, true),
        Some(AppState::Playing)
    );
    assert_eq!(pause_target(AppState::Playing, false, false), None);
}

#[test]
fn audio_volume_is_clamped_to_unit_interval() {
    let mut settings = AudioSettings::default();
    settings.set_master_volume(1.4);
    assert_close(settings.master_volume, 1.0);
    settings.set_master_volume(-0.2);
    assert_close(settings.master_volume, 0.0);
    settings.set_master_volume(0.35);
    assert_close(settings.master_volume, 0.35);
}

#[test]
fn achievements_are_idempotent_and_cover_all_seasons() {
    let mut achievements = Achievements::default();
    assert!(achievements.unlock(AchievementId::FirstHarvest));
    assert!(!achievements.unlock(AchievementId::FirstHarvest));
    assert!(achievements.is_unlocked(AchievementId::FirstHarvest));

    for season in [Season::Spring, Season::Summer, Season::Autumn] {
        assert_eq!(achievements.record_season(season), None);
    }
    assert_eq!(
        achievements.record_season(Season::Winter),
        Some(AchievementId::SeasonMaster)
    );
    assert_eq!(achievements.record_season(Season::Winter), None);
    assert!(achievements.summary().contains("Хозяин сезонов"));
}

#[test]
fn experience_levels_and_progression_bonuses_are_bounded() {
    let mut experience = Experience::default();
    assert_eq!(experience.add_experience(100), 1);
    assert_eq!(experience.level, 2);
    assert_eq!(experience.current, 0);
    assert_eq!(experience.next_level, 200);
    assert_eq!(experience.add_experience(200), 1);
    assert_eq!(experience.level, 3);

    let (max_energy, speed) = progression_bonuses(5);
    assert_close(max_energy, 140.0);
    assert_close(speed, 1.2);
    assert_eq!(progression_bonuses(1), (100.0, 1.0));
}

#[test]
fn horse_care_taming_and_stamina_gate_riding() {
    let mut horse = Horse::default();
    assert!(!horse.can_mount());
    for _ in 0..3 {
        horse.feed(HorseFood::Hay);
    }
    assert!(horse.can_mount());
    assert!(!horse.tamed);
    for _ in 0..7 {
        horse.feed(HorseFood::Carrot);
    }
    assert!(horse.tamed);
    assert_eq!(horse.affection, 100.0);

    assert!(horse.spend_stamina(100.0));
    assert_eq!(horse.state, HorseState::Tired);
    assert!(!horse.can_mount());
    assert!(!horse.spend_stamina(1.0));

    let mut thirsty_horse = Horse::default();
    thirsty_horse.tick_needs(200.0, false);
    assert_eq!(thirsty_horse.hunger, 0.0);
    assert_eq!(thirsty_horse.thirst, 0.0);
    assert_eq!(thirsty_horse.state, HorseState::Tired);
}

#[test]
fn hotbar_selection_and_inventory_sorting_are_safe() {
    let mut hotbar = Hotbar::default();
    assert_eq!(hotbar.active_item(), Some(ItemKind::Tool(Tool::Hands)));
    hotbar.select(8);
    assert_eq!(hotbar.active_item(), Some(ItemKind::Stone));
    hotbar.select(9);
    assert_eq!(hotbar.active, 8);
    assert_eq!(SortMode::Type.next(), SortMode::Count);
    assert_eq!(SortMode::Count.next(), SortMode::Alpha);
    assert_eq!(SortMode::Alpha.next(), SortMode::Type);

    let mut inventory = Inventory::default();
    inventory.collect_apple();
    inventory.collect_apple();
    inventory.collect_hay();
    assert_eq!(inventory.total_items(), 3);
    assert_eq!(inventory.used_slots(), 2);
    assert!(inventory.sorted_items().contains(&ItemKind::Hay));
    assert!(ItemKind::Hay.tooltip(&inventory).contains("Сено"));
    assert!(inventory.consume_hay());
    assert!(!inventory.consume_hay());
}

#[test]
fn hay_nodes_are_collectable_by_hands() {
    let node = HarvestNode::new(HarvestNodeKind::Hay);
    assert!(node.can_use(Tool::Hands));
    assert_eq!(node.reward, 1);
}

#[test]
fn regional_biomes_cover_swamp_lake_and_cave() {
    let config = WorldConfig::default();
    let map = BiomeMap::default();
    let ground = config.ground_y();
    assert_eq!(
        map.biome_at(Vec2::new(1500.0, ground), &config),
        Biome::Swamp
    );
    assert_eq!(
        map.biome_at(Vec2::new(2500.0, ground), &config),
        Biome::Lake
    );
    assert_eq!(map.biome_at(Vec2::new(0.0, ground), &config), Biome::Meadow);
    assert_eq!(
        map.biome_at(Vec2::new(0.0, ground - 200.0), &config),
        Biome::Cave
    );
    assert_close(terrain_height(&config, 1500.0), ground);
    assert_close(terrain_height(&config, 2500.0), ground);
    assert!(terrain_height(&config, 3000.0) > ground);
}

#[test]
fn biome_effects_change_movement_farm_and_light() {
    assert!(Biome::Swamp.speed_multiplier() < Biome::Meadow.speed_multiplier());
    assert!(Biome::Swamp.traction_multiplier() < Biome::Meadow.traction_multiplier());
    assert!(Biome::Swamp.crop_growth_multiplier() < Biome::Forest.crop_growth_multiplier());
    assert_eq!(Biome::Forest.crop_yield(1), 2);
    assert_eq!(Biome::Swamp.crop_yield(1), 1);
    assert!(Biome::Swamp.light_multiplier() < Biome::Lake.light_multiplier());
}

#[test]
fn frog_ai_follows_patrol_chase_attack_return() {
    assert_eq!(
        frog_next_state(FrogState::Patrol, 100.0, 360.0, true),
        FrogState::Chase
    );
    assert_eq!(
        frog_next_state(FrogState::Chase, 100.0, 360.0, true),
        FrogState::Attack
    );
    assert_eq!(
        frog_next_state(FrogState::Attack, 100.0, 360.0, false),
        FrogState::Chase
    );
    assert_eq!(
        frog_next_state(FrogState::Chase, 600.0, 360.0, true),
        FrogState::Return
    );
}

#[test]
fn mermaid_ai_follows_lurk_ambush_attack_retreat() {
    assert_eq!(
        mermaid_next_state(MermaidState::Lurk, 100.0, 430.0, true),
        MermaidState::Ambush
    );
    assert_eq!(
        mermaid_next_state(MermaidState::Ambush, 200.0, 430.0, true),
        MermaidState::RangedAttack
    );
    assert_eq!(
        mermaid_next_state(MermaidState::RangedAttack, 200.0, 430.0, false),
        MermaidState::Retreat
    );
    assert_eq!(
        mermaid_next_state(MermaidState::Retreat, 500.0, 430.0, true),
        MermaidState::Lurk
    );
}

#[test]
fn vodyanoy_has_three_health_phases_and_faster_rage() {
    assert_eq!(boss_phase_for_health(12, 12), BossPhase::Phase1);
    assert_eq!(boss_phase_for_health(6, 12), BossPhase::Phase2);
    assert_eq!(boss_phase_for_health(3, 12), BossPhase::Phase3);
    assert_eq!(boss_phase_for_health(0, 12), BossPhase::Defeated);
    assert!(
        boss_attack_interval(BossPhase::Phase3, 2.4) < boss_attack_interval(BossPhase::Phase1, 2.4)
    );
}

#[test]
fn fishing_conditions_filter_species_by_biome_weather_and_time() {
    let registry = FishRegistry::default();
    assert_eq!(registry.species.len(), 12);
    assert!(FishRarity::Legendary.xp_value() > FishRarity::Common.xp_value());
    let eel = registry.get(FishSpeciesId::GlassEel).unwrap();
    let night_rain = FishingConditions {
        biome: Biome::Swamp,
        season: Season::Spring,
        weather: Weather::Rain,
        day_phase: DayPhase::Night,
    };
    assert!(species_available(eel, night_rain));
    assert!(!species_available(
        eel,
        FishingConditions {
            day_phase: DayPhase::Day,
            ..night_rain
        }
    ));
    assert!(!species_available(
        eel,
        FishingConditions {
            biome: Biome::Lake,
            ..night_rain
        }
    ));
}

#[test]
fn fishing_choice_returns_an_available_species() {
    let registry = FishRegistry::default();
    let baits = BaitRegistry::default();
    let conditions = FishingConditions {
        biome: Biome::Lake,
        season: Season::Spring,
        weather: Weather::Clear,
        day_phase: DayPhase::Day,
    };
    let mut rng = SimpleRng::new(7);
    let selected = choose_fish(&registry, baits.get(BaitKind::Worm), conditions, &mut rng)
        .expect("common lake fish should be available");
    assert!(species_available(&selected, conditions));
}

#[test]
fn reeling_can_catch_fish_or_overload_the_line() {
    let registry = FishRegistry::default();
    let config = FishingConfig::default();
    let baits = BaitRegistry::default();
    let skill = FishingSkill::default();
    let rod = config.rod(crate::fishing::RodKind::Basic);
    let bait = baits.get(BaitKind::Worm);

    let common = registry.get(FishSpeciesId::MudPerch).unwrap();
    let mut game = FishingMinigame::start_reeling(common.id);
    for _ in 0..40 {
        if tick_reeling(&mut game, 0.1, true, common, rod, bait, &skill) != MinigameResult::Continue
        {
            break;
        }
    }
    assert_eq!(game.state, FishingMinigameState::Caught);

    let legendary = registry.get(FishSpeciesId::LegendaryWaterDragon).unwrap();
    let mut game = FishingMinigame::start_reeling(legendary.id);
    for _ in 0..50 {
        if tick_reeling(&mut game, 0.1, true, legendary, rod, bait, &skill)
            != MinigameResult::Continue
        {
            break;
        }
    }
    assert_eq!(game.state, FishingMinigameState::Escaped);
}

#[test]
fn fishing_skill_levels_unlock_rods_and_reduce_difficulty() {
    let mut skill = FishingSkill::default();
    assert_eq!(skill.add_xp(100), 1);
    assert_eq!(skill.level, 2);
    assert!(skill.difficulty_multiplier() < 1.0);
    let config = FishingConfig::default();
    assert!(!skill.unlocked_rod(config.rod(crate::fishing::RodKind::Carbon)));
    skill.level = 3;
    assert!(skill.unlocked_rod(config.rod(crate::fishing::RodKind::Carbon)));
}

#[test]
fn fish_and_baits_are_stored_in_inventory() {
    let mut inventory = Inventory::default();
    inventory.collect_fish(FishSpeciesId::MudPerch, 2);
    inventory.collect_bait(BaitKind::Worm, 3);
    assert_eq!(inventory.fish_count(FishSpeciesId::MudPerch), 2);
    assert_eq!(inventory.bait_count(BaitKind::Worm), 3);
    assert_eq!(inventory.total_items(), 5);
    assert_eq!(inventory.used_slots(), 2);
    assert!(
        inventory
            .sorted_items()
            .contains(&ItemKind::Fish(FishSpeciesId::MudPerch))
    );
    assert!(
        inventory
            .sorted_items()
            .contains(&ItemKind::Bait(BaitKind::Worm))
    );
    assert!(inventory.consume_bait(BaitKind::Worm));
    assert_eq!(inventory.bait_count(BaitKind::Worm), 2);
}
