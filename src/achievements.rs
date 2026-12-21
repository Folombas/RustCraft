use std::collections::HashSet;

use bevy::prelude::*;

use crate::audio::{AudioSettings, GameAudio, GameSound, play_game_sound};
use crate::horse::{Horse, HorseMounted};
use crate::progression::{Experience, LevelUp};
use crate::season::{Season, SeasonChanged};
use crate::vertical_farm::CropHarvested;
use crate::vodyanoy_boss::BossDefeated;

pub struct AchievementsPlugin;

impl Plugin for AchievementsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Achievements>()
            .add_message::<AchievementUnlocked>()
            .add_systems(
                Update,
                (handle_achievement_events, show_achievement_toasts)
                    .chain()
                    .run_if(crate::menu::gameplay_active),
            );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AchievementId {
    FirstHarvest,
    FirstRide,
    HorseTamed,
    SeasonMaster,
    Level5,
    Level10,
    VodyanoySlayer,
}

impl AchievementId {
    pub const ALL: [Self; 7] = [
        Self::FirstHarvest,
        Self::FirstRide,
        Self::HorseTamed,
        Self::SeasonMaster,
        Self::Level5,
        Self::Level10,
        Self::VodyanoySlayer,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::FirstHarvest => "Первый урожай",
            Self::FirstRide => "Первая поездка",
            Self::HorseTamed => "Лошадь приручена",
            Self::SeasonMaster => "Хозяин сезонов",
            Self::Level5 => "Уровень 5",
            Self::Level10 => "Уровень 10",
            Self::VodyanoySlayer => "Победа над Водяным",
        }
    }
}

#[derive(Resource, Debug, Clone, Default)]
pub struct Achievements {
    pub unlocked: HashSet<AchievementId>,
    season_mask: u8,
}

impl Achievements {
    pub fn unlock(&mut self, id: AchievementId) -> bool {
        self.unlocked.insert(id)
    }

    pub fn is_unlocked(&self, id: AchievementId) -> bool {
        self.unlocked.contains(&id)
    }

    pub fn record_season(&mut self, season: Season) -> Option<AchievementId> {
        let bit = match season {
            Season::Spring => 0b0001,
            Season::Summer => 0b0010,
            Season::Autumn => 0b0100,
            Season::Winter => 0b1000,
        };
        self.season_mask |= bit;
        if self.season_mask == 0b1111 && self.unlock(AchievementId::SeasonMaster) {
            Some(AchievementId::SeasonMaster)
        } else {
            None
        }
    }

    pub fn summary(&self) -> String {
        AchievementId::ALL
            .into_iter()
            .map(|id| {
                format!(
                    "{} {}",
                    if self.is_unlocked(id) { "[x]" } else { "[ ]" },
                    id.name()
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct AchievementUnlocked {
    pub id: AchievementId,
}

fn unlock(
    achievements: &mut Achievements,
    unlocked: &mut MessageWriter<AchievementUnlocked>,
    id: AchievementId,
) {
    if achievements.unlock(id) {
        unlocked.write(AchievementUnlocked { id });
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_achievement_events(
    mut crops: MessageReader<CropHarvested>,
    mut seasons: MessageReader<SeasonChanged>,
    mut levels: MessageReader<LevelUp>,
    mut mounted: MessageReader<HorseMounted>,
    mut bosses: MessageReader<BossDefeated>,
    horse_query: Query<&Horse>,
    experience_query: Query<&Experience>,
    mut achievements: ResMut<Achievements>,
    mut unlocked: MessageWriter<AchievementUnlocked>,
) {
    for _ in crops.read() {
        unlock(
            &mut achievements,
            &mut unlocked,
            AchievementId::FirstHarvest,
        );
    }
    for _ in mounted.read() {
        unlock(&mut achievements, &mut unlocked, AchievementId::FirstRide);
    }
    for _ in bosses.read() {
        unlock(
            &mut achievements,
            &mut unlocked,
            AchievementId::VodyanoySlayer,
        );
    }
    for horse in &horse_query {
        if horse.affection >= 100.0 {
            unlock(&mut achievements, &mut unlocked, AchievementId::HorseTamed);
        }
    }
    for event in seasons.read() {
        if let Some(id) = achievements.record_season(event.to) {
            unlock(&mut achievements, &mut unlocked, id);
        }
    }
    for event in levels.read() {
        if event.level >= 5 {
            unlock(&mut achievements, &mut unlocked, AchievementId::Level5);
        }
        if event.level >= 10 {
            unlock(&mut achievements, &mut unlocked, AchievementId::Level10);
        }
    }
    // Опыт за рубку дерева сразу меняет компонент, поэтому проверяем и текущий
    // уровень, а не только сообщения о повышении уровня.
    for experience in &experience_query {
        if experience.level >= 5 {
            unlock(&mut achievements, &mut unlocked, AchievementId::Level5);
        }
        if experience.level >= 10 {
            unlock(&mut achievements, &mut unlocked, AchievementId::Level10);
        }
    }
}

#[derive(Component)]
struct AchievementToast {
    remaining: f32,
}

fn show_achievement_toasts(
    mut commands: Commands,
    time: Res<Time>,
    mut events: MessageReader<AchievementUnlocked>,
    asset_server: Res<AssetServer>,
    audio: Res<GameAudio>,
    settings: Res<AudioSettings>,
    mut toast_query: Query<(Entity, &mut AchievementToast)>,
) {
    for (entity, mut toast) in &mut toast_query {
        toast.remaining -= time.delta_secs();
        if toast.remaining <= 0.0 {
            commands.entity(entity).despawn();
        }
    }

    for event in events.read() {
        play_game_sound(&mut commands, &audio, &settings, GameSound::Achievement);
        commands.spawn((
            Text::new(format!("Достижение: {}", event.id.name())),
            TextFont {
                font: asset_server.load("fonts/LiberationSans-Regular.ttf").into(),
                font_size: FontSize::Px(26.0),
                ..default()
            },
            TextColor(Color::srgb(1.0, 0.82, 0.30)),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(180.0),
                left: Val::Px(420.0),
                ..default()
            },
            AchievementToast { remaining: 4.0 },
        ));
    }
}
