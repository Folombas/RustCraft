// Слои 2D-сцены от дальнейших к ближним:
// горы < тайловый мир < тени < платформы < деревья и яблоки < игрок < ночной оверлей < небо < UI.
// Небо находится выше оверлея, поэтому его цвета не затемняются.

pub const MOUNTAINS_FAR: f32 = 0.01;
pub const MOUNTAINS_NEAR: f32 = 0.02;
pub const UNDERGROUND: f32 = 0.03;
pub const CAVE: f32 = 0.04;
pub const RIVER: f32 = 0.05;
pub const TILEMAP: f32 = 0.1;
pub const BIOME_DECOR: f32 = 0.15;
pub const SHADOW: f32 = 0.25;
pub const STATION: f32 = 0.31;
pub const TREE: f32 = 0.32;
pub const FARM: f32 = 0.33;
pub const APPLE: f32 = 0.34;
pub const STUMP: f32 = 0.335;
pub const RESOURCE: f32 = 0.345;
pub const CARROT: f32 = 0.35;
pub const PET: f32 = 0.36;
pub const ROBOT: f32 = 0.38;
pub const PARTICLE: f32 = 0.39;
pub const PLAYER: f32 = 0.4;
pub const SATELLITE: f32 = 0.7;
pub const NIGHT_OVERLAY: f32 = 0.8;
pub const SKY: f32 = 1.0;
