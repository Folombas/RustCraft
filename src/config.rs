use bevy::prelude::*;

/// Центральная конфигурация большого конечного мира.
///
/// Координаты мира центрированы: мир ограничен прямоугольником по X и Y,
/// а поверхность имеет отдельную высоту `surface_y`.
#[derive(Resource, Debug, Clone)]
pub struct WorldConfig {
    pub map_width: u32,
    pub map_height: u32,
    pub tile_size: f32,
    pub surface_y: f32,
    pub wall_thickness: f32,
    pub player_spawn: Vec2,
    pub seed: u64,
}

impl Default for WorldConfig {
    fn default() -> Self {
        let mut config = Self {
            // Несколько экранов по горизонтали и вертикали.
            map_width: 240,
            map_height: 150,
            tile_size: 32.0,
            surface_y: -608.0,
            wall_thickness: 32.0,
            player_spawn: Vec2::ZERO,
            seed: 42,
        };
        config.player_spawn = Vec2::new(0.0, config.ground_y() + 46.0);
        config
    }
}

impl WorldConfig {
    /// Полный размер мира в пикселях.
    pub fn world_size(&self) -> Vec2 {
        Vec2::new(
            self.map_width as f32 * self.tile_size,
            self.map_height as f32 * self.tile_size,
        )
    }

    /// Половина ширины мира, используемая для боковых стен.
    pub fn half_width(&self) -> f32 {
        self.world_size().x / 2.0
    }

    /// Базовая высота лужайки. Реальный рельеф может быть выше или ниже.
    pub fn ground_y(&self) -> f32 {
        self.surface_y
    }
}
