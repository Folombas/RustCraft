use bevy::app::AppExit;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::{ActivateOnPress, Button};

use crate::achievements::Achievements;
use crate::audio::{AudioSettings, GameAudio, GameSound, play_game_sound};
use crate::menu::{AppState, GameState};
use crate::progression::Experience;

pub struct PauseMenuPlugin;

impl Plugin for PauseMenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>()
            .init_resource::<PauseUiState>()
            .add_systems(Update, toggle_pause.run_if(in_state(GameState::Playing)))
            .add_systems(
                Update,
                (
                    pause_button_interaction,
                    update_pause_panels,
                    update_volume_text,
                )
                    .chain()
                    .run_if(in_state(AppState::Paused)),
            )
            .add_systems(OnEnter(AppState::Paused), spawn_pause_menu)
            .add_systems(OnExit(AppState::Paused), cleanup_pause_menu);
    }
}

#[derive(Resource, Default)]
struct PauseUiState {
    settings: bool,
    achievements: bool,
}

#[derive(Component)]
struct PauseRoot;

#[derive(Component)]
struct SettingsPanel;

#[derive(Component)]
struct AchievementsPanel;

#[derive(Component)]
struct VolumeText;

#[derive(Component, Clone, Copy)]
enum PauseAction {
    Resume,
    Settings,
    Achievements,
    VolumeDown,
    VolumeUp,
    Exit,
}

fn text_font(asset_server: &AssetServer, size: f32) -> TextFont {
    TextFont {
        font: asset_server.load("fonts/LiberationSans-Regular.ttf").into(),
        font_size: FontSize::Px(size),
        ..default()
    }
}

fn text_bundle(text: String, asset_server: &AssetServer, size: f32) -> impl Bundle {
    (
        Text::new(text),
        text_font(asset_server, size),
        TextColor(Color::WHITE),
    )
}

fn pause_button(
    parent: &mut ChildSpawnerCommands,
    asset_server: &AssetServer,
    action: PauseAction,
    label: &str,
) {
    parent
        .spawn((
            Button,
            ActivateOnPress,
            Hovered::default(),
            action,
            Node {
                width: Val::Px(300.0),
                height: Val::Px(52.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.25, 0.36, 0.48)),
        ))
        .with_children(|button| {
            button.spawn(text_bundle(label.to_string(), asset_server, 23.0));
        });
}

/// Чистый расчёт перехода между игрой и паузой. Enter работает только в паузе.
pub fn pause_target(state: AppState, escape: bool, enter: bool) -> Option<AppState> {
    if escape {
        return Some(match state {
            AppState::Playing => AppState::Paused,
            AppState::Paused => AppState::Playing,
        });
    }
    if enter && state == AppState::Paused {
        return Some(AppState::Playing);
    }
    None
}

fn toggle_pause(
    keyboard: Res<ButtonInput<KeyCode>>,
    state: Res<State<AppState>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut virtual_time: ResMut<Time<Virtual>>,
) {
    let escape = keyboard.just_pressed(KeyCode::Escape);
    let enter = keyboard.just_pressed(KeyCode::Enter);
    let Some(next) = pause_target(*state.get(), escape, enter) else {
        return;
    };
    if next == AppState::Paused {
        virtual_time.pause();
    } else {
        virtual_time.unpause();
    }
    next_state.set(next);
}

fn spawn_pause_menu(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    achievements: Res<Achievements>,
    experience_query: Query<&Experience>,
) {
    let level = experience_query
        .single()
        .map(|experience| experience.level)
        .unwrap_or(1);
    let achievements_text = format!("{}\n\nУровень игрока: {}", achievements.summary(), level);

    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(14.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.03, 0.08, 0.88)),
            PauseRoot,
        ))
        .with_children(|root| {
            root.spawn(text_bundle("Пауза".to_string(), &asset_server, 54.0));
            pause_button(root, &asset_server, PauseAction::Resume, "Продолжить");
            pause_button(root, &asset_server, PauseAction::Settings, "Настройки");
            pause_button(root, &asset_server, PauseAction::Achievements, "Достижения");
            pause_button(root, &asset_server, PauseAction::Exit, "Выйти из игры");

            root.spawn((
                Node {
                    width: Val::Px(420.0),
                    padding: UiRect::all(Val::Px(16.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.12, 0.16, 0.22)),
                SettingsPanel,
                Visibility::Hidden,
            ))
            .with_children(|panel| {
                panel.spawn(text_bundle(
                    "Настройки звука".to_string(),
                    &asset_server,
                    25.0,
                ));
                pause_button(panel, &asset_server, PauseAction::VolumeDown, "Громкость −");
                pause_button(panel, &asset_server, PauseAction::VolumeUp, "Громкость +");
                panel.spawn((
                    Text::new("Громкость: 100%"),
                    text_font(&asset_server, 22.0),
                    TextColor(Color::WHITE),
                    VolumeText,
                ));
            });

            root.spawn((
                Node {
                    width: Val::Px(520.0),
                    padding: UiRect::all(Val::Px(16.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.12, 0.16, 0.22)),
                AchievementsPanel,
                Visibility::Hidden,
            ))
            .with_children(|panel| {
                panel.spawn(text_bundle(achievements_text, &asset_server, 22.0));
            });
        });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn pause_button_interaction(
    mut commands: Commands,
    mut interaction_query: Query<(&PauseAction, Has<Pressed>), (With<Button>, Changed<Pressed>)>,
    mut next_state: ResMut<NextState<AppState>>,
    mut ui: ResMut<PauseUiState>,
    mut audio_settings: ResMut<AudioSettings>,
    audio: Res<GameAudio>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut exit: MessageWriter<AppExit>,
) {
    for (action, pressed) in &mut interaction_query {
        if !pressed {
            continue;
        }
        let playback_settings = *audio_settings;
        play_game_sound(&mut commands, &audio, &playback_settings, GameSound::Ui);
        match action {
            PauseAction::Resume => {
                virtual_time.unpause();
                next_state.set(AppState::Playing);
            }
            PauseAction::Settings => ui.settings = !ui.settings,
            PauseAction::Achievements => ui.achievements = !ui.achievements,
            PauseAction::VolumeDown => {
                let volume = audio_settings.master_volume - 0.1;
                audio_settings.set_master_volume(volume);
            }
            PauseAction::VolumeUp => {
                let volume = audio_settings.master_volume + 0.1;
                audio_settings.set_master_volume(volume);
            }
            PauseAction::Exit => {
                exit.write(AppExit::Success);
            }
        }
    }
}

fn update_pause_panels(
    ui: Res<PauseUiState>,
    mut settings_query: Query<&mut Visibility, (With<SettingsPanel>, Without<AchievementsPanel>)>,
    mut achievements_query: Query<
        &mut Visibility,
        (With<AchievementsPanel>, Without<SettingsPanel>),
    >,
) {
    for mut visibility in &mut settings_query {
        *visibility = if ui.settings {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    for mut visibility in &mut achievements_query {
        *visibility = if ui.achievements {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

fn update_volume_text(settings: Res<AudioSettings>, mut query: Query<&mut Text, With<VolumeText>>) {
    for mut text in &mut query {
        text.0 = format!(
            "Громкость: {}%",
            (settings.master_volume * 100.0).round() as u32
        );
    }
}

fn cleanup_pause_menu(mut commands: Commands, query: Query<Entity, With<PauseRoot>>) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
}
