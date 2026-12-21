use avian2d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;

use crate::config::WorldConfig;
use crate::layers;
use crate::world::{WorldObject, WorldObjectKind};

pub const MAX_TERRAIN_SLOPE: f32 = 0.3;
pub const TERRAIN_THICKNESS: f32 = 64.0;
pub const CAVE_ENTRANCE_X: f32 = -900.0;
pub const CAVE_ENTRANCE_HALF_WIDTH: f32 = 80.0;
pub const UNDERGROUND_DROP: f32 = 520.0;
const SAMPLE_STEP: f32 = 64.0;

/// Высота рельефа относительно базовой лужайки. Контрольные точки заданы
/// так, что наклон каждого линейного участка не превышает 30%.
const CONTROL_POINTS: &[(f32, f32)] = &[
    (-3840.0, 552.0),
    (-3600.0, 480.0),
    (-3200.0, 360.0),
    (-2800.0, 240.0),
    (-2400.0, 360.0),
    (-2000.0, 240.0),
    (-1600.0, 120.0),
    (-1200.0, 0.0),
    (1200.0, 0.0),
    // Плоские участки для болота и озера; наклон последующих холмов остаётся <= 0.3.
    (1600.0, 0.0),
    (2000.0, 0.0),
    (2400.0, 0.0),
    (2800.0, 0.0),
    (3000.0, 60.0),
    (3200.0, 120.0),
    (3600.0, 240.0),
    (3840.0, 312.0),
];

/// Детерминированная высота рельефа относительно `ground_y`.
pub fn relative_height(x: f32) -> f32 {
    if x <= CONTROL_POINTS[0].0 {
        return CONTROL_POINTS[0].1;
    }
    for pair in CONTROL_POINTS.windows(2) {
        let (x0, y0) = pair[0];
        let (x1, y1) = pair[1];
        if x >= x0 && x <= x1 {
            let t = (x - x0) / (x1 - x0);
            return y0 + (y1 - y0) * t;
        }
    }
    CONTROL_POINTS[CONTROL_POINTS.len() - 1].1
}

/// Высота физической поверхности в мировой координате X.
pub fn terrain_height(config: &WorldConfig, x: f32) -> f32 {
    config.ground_y() + relative_height(x)
}

pub fn in_cave_entrance(x: f32) -> bool {
    (x - CAVE_ENTRANCE_X).abs() < CAVE_ENTRANCE_HALF_WIDTH
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerrainSegment {
    pub start: Vec2,
    pub end: Vec2,
}

impl TerrainSegment {
    pub fn delta(&self) -> Vec2 {
        self.end - self.start
    }

    pub fn length(&self) -> f32 {
        self.delta().length()
    }

    pub fn angle(&self) -> f32 {
        self.delta().y.atan2(self.delta().x)
    }

    pub fn slope(&self) -> f32 {
        let delta = self.delta();
        (delta.y / delta.x).abs()
    }
}

fn sample_coordinates(config: &WorldConfig) -> Vec<f32> {
    let half_width = config.half_width();
    let mut coordinates = vec![-half_width, half_width];
    let mut x = -half_width + SAMPLE_STEP;
    while x < half_width {
        coordinates.push(x);
        x += SAMPLE_STEP;
    }
    for (control_x, _) in CONTROL_POINTS {
        if *control_x > -half_width && *control_x < half_width {
            coordinates.push(*control_x);
        }
    }
    for x in [
        CAVE_ENTRANCE_X - CAVE_ENTRANCE_HALF_WIDTH,
        CAVE_ENTRANCE_X + CAVE_ENTRANCE_HALF_WIDTH,
    ] {
        if x > -half_width && x < half_width {
            coordinates.push(x);
        }
    }
    coordinates.sort_by(|left, right| left.total_cmp(right));
    coordinates.dedup_by(|left, right| (*left - *right).abs() < 0.01);
    coordinates
}

/// Разбивает рельеф на отрезки. Каждый сегмент можно напрямую превратить
/// в повёрнутый прямоугольный collider.
pub fn terrain_segments(config: &WorldConfig) -> Vec<TerrainSegment> {
    let segments: Vec<TerrainSegment> = sample_coordinates(config)
        .windows(2)
        .map(|pair| TerrainSegment {
            start: Vec2::new(pair[0], terrain_height(config, pair[0])),
            end: Vec2::new(pair[1], terrain_height(config, pair[1])),
        })
        .collect();
    for segment in &segments {
        debug_assert!(
            segment.slope() <= MAX_TERRAIN_SLOPE + 0.0001,
            "terrain slope exceeds 30%: {segment:?}"
        );
    }
    segments
}

fn segment_transform(segment: &TerrainSegment, z: f32) -> Transform {
    let delta = segment.delta();
    let length = delta.length();
    let direction = delta / length;
    let normal = Vec2::new(-direction.y, direction.x);
    let midpoint = (segment.start + segment.end) * 0.5;
    // Верхний край прямоугольника совпадает с линией рельефа.
    let center = midpoint - normal * (TERRAIN_THICKNESS / 2.0);
    let mut transform = Transform::from_xyz(center.x, center.y, z);
    transform.rotation = Quat::from_rotation_z(segment.angle());
    transform
}

pub(crate) fn visibility_bundle() -> impl Bundle {
    (
        Visibility::default(),
        InheritedVisibility::default(),
        ViewVisibility::default(),
    )
}

pub(crate) fn heightfield_heights(config: &WorldConfig, min_x: f32, max_x: f32) -> Vec<f32> {
    const MAX_CELL_WIDTH: f32 = 16.0;
    let width = max_x - min_x;
    let cells = (width / MAX_CELL_WIDTH).ceil().max(1.0) as usize;
    (0..=cells)
        .map(|index| {
            let x = min_x + width * index as f32 / cells as f32;
            terrain_height(config, x)
        })
        .collect()
}

fn spawn_heightfield(
    commands: &mut Commands,
    config: &WorldConfig,
    level_root: Entity,
    min_x: f32,
    max_x: f32,
) {
    let width = max_x - min_x;
    if width <= 0.0 {
        return;
    }
    let heights = heightfield_heights(config, min_x, max_x);
    commands.spawn((
        RigidBody::Static,
        // Heightfield идёт по X, а heights задают абсолютную Y высоту.
        Collider::heightfield(heights, Vec2::new(width, 1.0)),
        Transform::from_xyz((min_x + max_x) * 0.5, 0.0, layers::TILEMAP),
        WorldObject::new(WorldObjectKind::Terrain),
        visibility_bundle(),
        ChildOf(level_root),
    ));
}

/// Создаёт непрерывный рельеф. В месте входа в пещеру оставлен вертикальный
/// шахтный проём с натуральными каменными уступами.
pub fn spawn_terrain(
    commands: &mut Commands,
    asset_server: &AssetServer,
    config: &WorldConfig,
    level_root: Entity,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
) {
    let dirt = asset_server.load("tiles/dirt.png");
    let grass = asset_server.load("tiles/grass.png");
    let world_bottom = -config.world_size().y / 2.0;
    let half_width = config.half_width();
    spawn_heightfield(
        commands,
        config,
        level_root,
        -half_width,
        CAVE_ENTRANCE_X - CAVE_ENTRANCE_HALF_WIDTH,
    );
    spawn_heightfield(
        commands,
        config,
        level_root,
        CAVE_ENTRANCE_X + CAVE_ENTRANCE_HALF_WIDTH,
        half_width,
    );
    for segment in terrain_segments(config) {
        let midpoint_x = (segment.start.x + segment.end.x) * 0.5;
        if in_cave_entrance(midpoint_x) {
            continue;
        }
        let length = segment.length();
        let relative_height = relative_height(midpoint_x);
        let (dirt_color, grass_color) = terrain_colors(relative_height);
        // Вертикальные стороны и общие вершины соседних quads не оставляют
        // треугольных просветов на стыках наклонных сегментов.
        let a = [segment.start.x, segment.start.y, 0.0];
        let b = [segment.end.x, segment.end.y, 0.0];
        let c = [segment.end.x, world_bottom, 0.0];
        let d = [segment.start.x, world_bottom, 0.0];
        let mut fill_mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        fill_mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![a, d, c, a, c, b]);
        commands.spawn((
            Mesh2d(meshes.add(fill_mesh)),
            MeshMaterial2d(materials.add(Color::srgb(0.30, 0.20, 0.14))),
            Transform::from_xyz(0.0, 0.0, layers::UNDERGROUND + 0.005),
            visibility_bundle(),
            ChildOf(level_root),
        ));
        let transform = segment_transform(&segment, layers::TILEMAP);
        commands
            .spawn((
                Sprite {
                    image: dirt.clone(),
                    custom_size: Some(Vec2::new(length + 8.0, TERRAIN_THICKNESS)),
                    color: dirt_color,
                    ..default()
                },
                transform,
                WorldObject::new(WorldObjectKind::TerrainVisual),
                visibility_bundle(),
                ChildOf(level_root),
            ))
            .with_children(|parent| {
                parent.spawn((
                    Sprite {
                        image: grass.clone(),
                        custom_size: Some(Vec2::new(length + 8.0, 12.0)),
                        color: grass_color,
                        ..default()
                    },
                    Transform::from_xyz(0.0, TERRAIN_THICKNESS / 2.0 - 6.0, 0.01),
                    visibility_bundle(),
                ));
            });
    }
}

fn terrain_colors(relative_height: f32) -> (Color, Color) {
    if relative_height >= 400.0 {
        // Заснеженные вершины.
        (Color::srgb(0.42, 0.45, 0.50), Color::srgb(0.92, 0.96, 1.0))
    } else if relative_height >= 240.0 {
        // Скалы и редкая растительность.
        (Color::srgb(0.48, 0.43, 0.38), Color::srgb(0.42, 0.50, 0.38))
    } else if relative_height >= 100.0 {
        // Хвойный лес.
        (Color::srgb(0.48, 0.34, 0.22), Color::srgb(0.20, 0.42, 0.24))
    } else {
        (Color::WHITE, Color::WHITE)
    }
}

#[derive(Component)]
pub struct River;

/// Подземный фон, пол, река и вход в пещеру.
pub fn spawn_underground(commands: &mut Commands, config: &WorldConfig, level_root: Entity) {
    let world = config.world_size();
    let world_bottom = -world.y / 2.0;
    let surface = config.ground_y();
    let underground_height = surface - world_bottom;
    commands.spawn((
        Sprite::from_color(
            Color::srgb(0.20, 0.12, 0.09),
            Vec2::new(world.x + 400.0, underground_height),
        ),
        Transform::from_xyz(0.0, (surface + world_bottom) * 0.5, layers::UNDERGROUND),
        visibility_bundle(),
        ChildOf(level_root),
    ));

    let floor_y = surface - UNDERGROUND_DROP;
    commands.spawn((
        RigidBody::Static,
        Collider::rectangle(world.x + 400.0, 64.0),
        Sprite::from_color(
            Color::srgb(0.30, 0.22, 0.17),
            Vec2::new(world.x + 400.0, 64.0),
        ),
        Transform::from_xyz(0.0, floor_y - 32.0, layers::TILEMAP - 0.02),
        WorldObject::new(WorldObjectKind::CaveFloor),
        visibility_bundle(),
        ChildOf(level_root),
    ));

    commands.spawn((
        River,
        Sprite::from_color(
            Color::srgba(0.10, 0.42, 0.72, 0.72),
            Vec2::new(world.x, 28.0),
        ),
        Transform::from_xyz(0.0, floor_y + 24.0, layers::RIVER),
        visibility_bundle(),
        ChildOf(level_root),
    ));

    // Тёмная камеру вокруг входа делает проём читаемым как пещеру.
    commands.spawn((
        Sprite::from_color(
            Color::srgb(0.08, 0.06, 0.06),
            Vec2::new(520.0, UNDERGROUND_DROP),
        ),
        Transform::from_xyz(
            CAVE_ENTRANCE_X,
            surface - UNDERGROUND_DROP * 0.5,
            layers::CAVE,
        ),
        visibility_bundle(),
        ChildOf(level_root),
    ));

    for side in [-1.0, 1.0] {
        let x = CAVE_ENTRANCE_X + side * CAVE_ENTRANCE_HALF_WIDTH;
        commands.spawn((
            RigidBody::Static,
            Collider::rectangle(32.0, UNDERGROUND_DROP),
            Sprite::from_color(
                Color::srgb(0.34, 0.27, 0.22),
                Vec2::new(32.0, UNDERGROUND_DROP),
            ),
            Transform::from_xyz(x, surface - UNDERGROUND_DROP * 0.5, layers::TILEMAP - 0.01),
            WorldObject::new(WorldObjectKind::CaveWall),
            visibility_bundle(),
            ChildOf(level_root),
        ));
    }

    // Уступы расположены с чередованием сторон: их можно проходить вниз
    // и подниматься обратно без добавления неестественных платформ.
    for (index, height) in (80..=480).step_by(80).enumerate() {
        let side = if index % 2 == 0 { -1.0 } else { 1.0 };
        let x = CAVE_ENTRANCE_X + side * 40.0;
        let y = surface - height as f32;
        commands.spawn((
            RigidBody::Static,
            Collider::rectangle(90.0, 16.0),
            Sprite::from_color(Color::srgb(0.40, 0.34, 0.29), Vec2::new(90.0, 16.0)),
            Transform::from_xyz(x, y - 8.0, layers::TILEMAP + 0.01),
            WorldObject::new(WorldObjectKind::CaveLedge),
            visibility_bundle(),
            ChildOf(level_root),
        ));
    }
}

/// Небольшой детерминированный генератор для декоративных объектов биомов.
pub struct SimpleRng(pub u64);

impl SimpleRng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }

    pub fn range(&mut self, min: f32, max: f32) -> f32 {
        let t = ((self.next_u64() >> 32) as f32) / (u32::MAX as f32);
        min + t * (max - min)
    }
}
