use bevy::prelude::*;

/// Короткие CC0-эффекты действий с ресурсами.
#[derive(Resource)]
pub struct SoundEffects {
    pub chop: Handle<AudioSource>,
    pub tree_fall: Handle<AudioSource>,
    pub mine: Handle<AudioSource>,
    pub craft: Handle<AudioSource>,
}

impl FromWorld for SoundEffects {
    fn from_world(world: &mut World) -> Self {
        let assets = world.resource::<AssetServer>();
        Self {
            chop: assets.load("sounds/chop.ogg"),
            tree_fall: assets.load("sounds/tree_fall.ogg"),
            mine: assets.load("sounds/mine.ogg"),
            craft: assets.load("sounds/craft.ogg"),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Sound {
    Chop,
    TreeFall,
    Mine,
    Craft,
}

/// Одноразовый плеер автоматически удаляется после проигрывания.
pub fn play_sound(commands: &mut Commands, sounds: &SoundEffects, sound: Sound) {
    let handle = match sound {
        Sound::Chop => sounds.chop.clone(),
        Sound::TreeFall => sounds.tree_fall.clone(),
        Sound::Mine => sounds.mine.clone(),
        Sound::Craft => sounds.craft.clone(),
    };
    commands.spawn((AudioPlayer::new(handle), PlaybackSettings::DESPAWN));
}
