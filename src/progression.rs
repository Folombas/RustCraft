use bevy::prelude::*;

use crate::config::WorldConfig;
use crate::energy::Energy;
use crate::menu::GameState;
use crate::movement::Mover;
use crate::player::Player;
use crate::terrain::CAVE_ENTRANCE_X;

pub struct ProgressionPlugin;

impl Plugin for ProgressionPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<ExperienceEvent>()
            .add_message::<LevelUp>()
            .add_systems(OnEnter(GameState::Playing), spawn_hud)
            .add_systems(OnExit(GameState::Playing), cleanup_hud)
            .add_systems(
                Update,
                (
                    handle_experience_events,
                    cave_discovery,
                    apply_progression,
                    update_hud,
                )
                    .chain()
                    .run_if(crate::menu::gameplay_active),
            );
    }
}

/// Опыт и уровень игрока. next_level — необходимый запас для следующего уровня.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Experience {
    pub current: u32,
    pub level: u32,
    pub next_level: u32,
}

impl Default for Experience {
    fn default() -> Self {
        Self {
            current: 0,
            level: 1,
            next_level: 100,
        }
    }
}

impl Experience {
    /// Возвращает число полученных уровней за одну порцию опыта.
    pub fn add_experience(&mut self, amount: u32) -> u32 {
        self.current = self.current.saturating_add(amount);
        self.next_level = self.next_level.max(1);
        let mut levels = 0;
        while self.current >= self.next_level {
            self.current -= self.next_level;
            self.level = self.level.saturating_add(1);
            self.next_level = self.next_level.saturating_mul(2);
            levels += 1;
        }
        levels
    }
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExperienceEvent {
    pub amount: u32,
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelUp {
    pub level: u32,
}

fn handle_experience_events(
    mut events: MessageReader<ExperienceEvent>,
    mut query: Query<&mut Experience>,
    mut level_up: MessageWriter<LevelUp>,
) {
    let Ok(mut experience) = query.single_mut() else {
        return;
    };
    for event in events.read() {
        if experience.add_experience(event.amount) > 0 {
            level_up.write(LevelUp {
                level: experience.level,
            });
        }
    }
}

/// Бонусы уровня: +10 максимальной энергии и +5% скорости за каждый уровень.
pub fn progression_bonuses(level: u32) -> (f32, f32) {
    let levels = level.saturating_sub(1);
    (
        100.0 + (levels * 10) as f32,
        1.0 + (levels * 5) as f32 / 100.0,
    )
}

fn apply_progression(mut query: Query<(&Experience, &mut Energy, &mut Mover)>) {
    for (experience, mut energy, mut mover) in &mut query {
        let (target_max, speed_multiplier) = progression_bonuses(experience.level);
        if energy.max != target_max {
            let fraction = energy.fraction();
            energy.max = target_max;
            energy.current = (fraction * target_max).min(target_max);
        }
        mover.progression_speed_multiplier = speed_multiplier;
    }
}

fn cave_discovery(
    player_query: Query<&Transform, With<Player>>,
    config: Res<WorldConfig>,
    mut events: MessageWriter<ExperienceEvent>,
    mut discovered: Local<bool>,
) {
    if *discovered {
        return;
    }
    let Ok(transform) = player_query.single() else {
        return;
    };
    let position = transform.translation.truncate();
    if (position.x - CAVE_ENTRANCE_X).abs() < 100.0 && position.y < config.ground_y() - 100.0 {
        *discovered = true;
        events.write(ExperienceEvent { amount: 15 });
    }
}

#[derive(Component)]
struct ProgressionHudRoot;

#[derive(Component)]
struct ExperienceHudText;

#[derive(Component)]
struct ExperienceBar;

fn spawn_hud(mut commands: Commands, asset_server: Res<AssetServer>) {
    let font = asset_server.load("fonts/LiberationSans-Regular.ttf");
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(24.0),
                top: Val::Px(110.0),
                width: Val::Px(260.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.07, 0.12, 0.75)),
            ProgressionHudRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Text::new("Уровень 1"),
                TextFont {
                    font: font.clone().into(),
                    font_size: FontSize::Px(20.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                ExperienceHudText,
            ));
            root.spawn((
                Node {
                    width: Val::Px(240.0),
                    height: Val::Px(12.0),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.20, 0.22, 0.28)),
            ))
            .with_children(|bar| {
                bar.spawn((
                    Node {
                        width: Val::Percent(0.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.95, 0.72, 0.25)),
                    ExperienceBar,
                ));
            });
        });
}

fn update_hud(
    experience_query: Query<&Experience>,
    mut text_query: Query<&mut Text, With<ExperienceHudText>>,
    mut bar_query: Query<&mut Node, With<ExperienceBar>>,
) {
    let Ok(experience) = experience_query.single() else {
        return;
    };
    for mut text in &mut text_query {
        text.0 = format!(
            "Уровень {} | Опыт {}/{}",
            experience.level, experience.current, experience.next_level
        );
    }
    let fraction = experience.current as f32 / experience.next_level.max(1) as f32;
    for mut node in &mut bar_query {
        node.width = Val::Percent(fraction.clamp(0.0, 1.0) * 100.0);
    }
}

fn cleanup_hud(mut commands: Commands, query: Query<Entity, With<ProgressionHudRoot>>) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
}
