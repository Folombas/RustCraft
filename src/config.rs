use bevy::prelude::*;

/// Центральная конфигурация игрового мира.
///
/// Все размеры указаны в пикселях, а seed используется для детерминированной
/// генерации платформ. Ресурс можно заменить до входа в состояние Playing.
#[derive(Resource, Debug, Clone)]
pub struct WorldConfig {
    pub map_width: u32,
    pub map_height: u32,
    pub tile_size: f32,
    pub ground_rows: u32,
    pub wall_thickness: f32,
    pub wall_height: f32,
    pub player_spawn: Vec2,
    pub seed: u64,
}

impl Default for WorldConfig {
    fn default() -> Self {
        Self {
            map_width: 40,
            map_height: 25,
            tile_size: 32.0,
            ground_rows: 3,
            wall_thickness: 32.0,
            wall_height: 2000.0,
            player_spawn: Vec2::new(0.0, 180.0),
            seed: 42,
        }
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

    /// Мировая позиция центра тайла при якорении TilemapAnchor::Center.
    pub fn tile_center(&self, x: u32, y: u32) -> Vec2 {
        Vec2::new(
            (x as f32 - (self.map_width as f32 - 1.0) / 2.0) * self.tile_size,
            (y as f32 - (self.map_height as f32 - 1.0) / 2.0) * self.tile_size,
        )
    }
}
