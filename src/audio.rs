use bevy::audio::Volume;
use bevy::prelude::*;

/// Ресурсы звука вынесены в отдельный плагин, чтобы UI и игровые системы
/// использовали одну общую громкость.
pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SoundEffects>()
            .init_resource::<GameAudio>()
            .init_resource::<AudioSettings>()
            .add_message::<DamageEvent>()
            .add_systems(Update, play_damage_events);
    }
}

/// Событие урона можно отправлять из будущих боевых систем без изменения аудио.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamageEvent;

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

#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct AudioSettings {
    pub master_volume: f32,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self { master_volume: 1.0 }
    }
}

impl AudioSettings {
    pub fn set_master_volume(&mut self, volume: f32) {
        self.master_volume = volume.clamp(0.0, 1.0);
    }
}

/// Общие обработчики событий. Файлы уже находятся в assets/sounds и имеют CC0-лицензию;
/// отсутствие нового файла не должно приводить к падению игры.
#[derive(Resource)]
pub struct GameAudio {
    pub jump: Handle<AudioSource>,
    pub land: Handle<AudioSource>,
    pub pickup: Handle<AudioSource>,
    pub eat: Handle<AudioSource>,
    pub damage: Handle<AudioSource>,
    pub season: Handle<AudioSource>,
    pub ui: Handle<AudioSource>,
    pub horse: Handle<AudioSource>,
    pub achievement: Handle<AudioSource>,
    pub swamp: Handle<AudioSource>,
    pub lake: Handle<AudioSource>,
    pub splash: Handle<AudioSource>,
    pub bite: Handle<AudioSource>,
    pub victory: Handle<AudioSource>,
    pub frog: Handle<AudioSource>,
    pub boss: Handle<AudioSource>,
    pub reel: Handle<AudioSource>,
}

impl FromWorld for GameAudio {
    fn from_world(world: &mut World) -> Self {
        let assets = world.resource::<AssetServer>();
        Self {
            jump: assets.load("sounds/craft.ogg"),
            land: assets.load("sounds/mine.ogg"),
            pickup: assets.load("sounds/craft.ogg"),
            eat: assets.load("sounds/chop.ogg"),
            damage: assets.load("sounds/tree_fall.ogg"),
            season: assets.load("sounds/craft.ogg"),
            ui: assets.load("sounds/craft.ogg"),
            horse: assets.load("sounds/mine.ogg"),
            achievement: assets.load("sounds/craft.ogg"),
            swamp: assets.load("sounds/tree_fall.ogg"),
            lake: assets.load("sounds/mine.ogg"),
            splash: assets.load("sounds/mine.ogg"),
            bite: assets.load("sounds/craft.ogg"),
            victory: assets.load("sounds/craft.ogg"),
            frog: assets.load("sounds/chop.ogg"),
            boss: assets.load("sounds/tree_fall.ogg"),
            reel: assets.load("sounds/craft.ogg"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameSound {
    Jump,
    Land,
    Pickup,
    Eat,
    Damage,
    Season,
    Ui,
    Horse,
    Achievement,
    Swamp,
    Lake,
    Splash,
    Bite,
    Victory,
    Frog,
    Boss,
    Reel,
}

impl GameAudio {
    pub fn handle(&self, sound: GameSound) -> Handle<AudioSource> {
        match sound {
            GameSound::Jump => self.jump.clone(),
            GameSound::Land => self.land.clone(),
            GameSound::Pickup => self.pickup.clone(),
            GameSound::Eat => self.eat.clone(),
            GameSound::Damage => self.damage.clone(),
            GameSound::Season => self.season.clone(),
            GameSound::Ui => self.ui.clone(),
            GameSound::Horse => self.horse.clone(),
            GameSound::Achievement => self.achievement.clone(),
            GameSound::Swamp => self.swamp.clone(),
            GameSound::Lake => self.lake.clone(),
            GameSound::Splash => self.splash.clone(),
            GameSound::Bite => self.bite.clone(),
            GameSound::Victory => self.victory.clone(),
            GameSound::Frog => self.frog.clone(),
            GameSound::Boss => self.boss.clone(),
            GameSound::Reel => self.reel.clone(),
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

fn spawn_audio(commands: &mut Commands, handle: Handle<AudioSource>, volume: f32) {
    commands.spawn((
        AudioPlayer::new(handle),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume.clamp(0.0, 1.0))),
    ));
}

/// Одноразовый плеер автоматически удаляется после проигрывания.
pub fn play_sound(
    commands: &mut Commands,
    sounds: &SoundEffects,
    settings: &AudioSettings,
    sound: Sound,
) {
    let handle = match sound {
        Sound::Chop => sounds.chop.clone(),
        Sound::TreeFall => sounds.tree_fall.clone(),
        Sound::Mine => sounds.mine.clone(),
        Sound::Craft => sounds.craft.clone(),
    };
    spawn_audio(commands, handle, settings.master_volume);
}

pub fn play_game_sound(
    commands: &mut Commands,
    audio: &GameAudio,
    settings: &AudioSettings,
    sound: GameSound,
) {
    spawn_audio(commands, audio.handle(sound), settings.master_volume);
}

fn play_damage_events(
    mut commands: Commands,
    mut events: MessageReader<DamageEvent>,
    audio: Res<GameAudio>,
    settings: Res<AudioSettings>,
) {
    for _ in events.read() {
        play_game_sound(&mut commands, &audio, &settings, GameSound::Damage);
    }
}
