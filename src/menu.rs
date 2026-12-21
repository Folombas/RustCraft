use bevy::app::AppExit;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::{ActivateOnPress, Button};

use crate::audio::{AudioSettings, GameAudio, GameSound, play_game_sound};

#[derive(States, Default, Debug, Clone, PartialEq, Eq, Hash)]
pub enum GameState {
    #[default]
    MainMenu,
    Playing,
}

/// Состояние паузы существует отдельно от стартового меню.
#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    Playing,
    Paused,
}

/// Игровые системы работают только вне стартового меню и паузы.
pub fn gameplay_active(game: Res<State<GameState>>, app: Res<State<AppState>>) -> bool {
    game.get() == &GameState::Playing && app.get() == &AppState::Playing
}

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<GameState>()
            .init_resource::<MenuState>()
            .add_systems(OnEnter(GameState::MainMenu), spawn_menu)
            .add_systems(
                Update,
                (menu_input, menu_button_interaction)
                    .chain()
                    .run_if(in_state(GameState::MainMenu)),
            )
            .add_systems(OnExit(GameState::MainMenu), cleanup_menu);
    }
}

#[derive(Component)]
struct MenuRoot;

#[derive(Component)]
struct MenuHelpRoot;

#[derive(Resource, Default)]
struct MenuState {
    show_help: bool,
}

#[derive(Component, Clone, Copy)]
enum MenuButtonAction {
    Start,
    Help,
    CloseHelp,
    Exit,
}

fn text_font(asset_server: &AssetServer, size: f32) -> TextFont {
    TextFont {
        font: asset_server.load("fonts/LiberationSans-Regular.ttf").into(),
        font_size: FontSize::Px(size),
        ..default()
    }
}

fn text_bundle(text: String, font: TextFont, color: Color) -> impl Bundle {
    (Text::new(text), font, TextColor(color))
}

fn button_node(width: f32, height: f32) -> Node {
    Node {
        width: Val::Px(width),
        height: Val::Px(height),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

fn spawn_menu_button(
    parent: &mut ChildSpawnerCommands,
    asset_server: &AssetServer,
    action: MenuButtonAction,
    label: &str,
    color: Color,
) {
    parent
        .spawn((
            Button,
            ActivateOnPress,
            Hovered::default(),
            action,
            button_node(310.0, 58.0),
            BackgroundColor(color),
        ))
        .with_children(|button| {
            button.spawn(text_bundle(
                label.to_string(),
                text_font(asset_server, 25.0),
                Color::WHITE,
            ));
        });
}

fn spawn_menu(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                padding: UiRect::all(Val::Px(32.0)),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(18.0),
                ..default()
            },
            BackgroundColor(Color::srgb(0.07, 0.10, 0.16)),
            MenuRoot,
        ))
        .with_children(|root| {
            root.spawn(text_bundle(
                "RustCraft".to_string(),
                text_font(&asset_server, 72.0),
                Color::srgb(1.0, 0.75, 0.2),
            ));
            root.spawn((
                ImageNode::new(asset_server.load("human/human_portrait.png")),
                Node {
                    width: Val::Px(96.0),
                    height: Val::Px(128.0),
                    ..default()
                },
            ));
            root.spawn(text_bundle(
                "Человек, зайка-питомец и робот-помощник".to_string(),
                text_font(&asset_server, 27.0),
                Color::srgb(0.85, 0.92, 1.0),
            ));

            root.spawn((Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(12.0),
                ..default()
            },))
                .with_children(|buttons| {
                    spawn_menu_button(
                        buttons,
                        &asset_server,
                        MenuButtonAction::Start,
                        "Начать игру",
                        Color::srgb(0.30, 0.55, 0.28),
                    );
                    spawn_menu_button(
                        buttons,
                        &asset_server,
                        MenuButtonAction::Help,
                        "Управление",
                        Color::srgb(0.25, 0.35, 0.55),
                    );
                    spawn_menu_button(
                        buttons,
                        &asset_server,
                        MenuButtonAction::Exit,
                        "Выйти из игры",
                        Color::srgb(0.55, 0.25, 0.25),
                    );
                });
            root.spawn(text_bundle(
                "Enter / Space — начать   •   H — управление".to_string(),
                text_font(&asset_server, 20.0),
                Color::srgb(0.75, 0.82, 0.90),
            ));
        });
}

fn spawn_help(commands: &mut Commands, asset_server: &AssetServer) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.03, 0.08, 0.82)),
            MenuHelpRoot,
        ))
        .with_children(|overlay| {
            overlay
                .spawn((
                    Node {
                        width: Val::Px(720.0),
                        height: Val::Px(640.0),
                        padding: UiRect::all(Val::Px(30.0)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(18.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.13, 0.16, 0.20)),
                ))
                .with_children(|panel| {
                    panel.spawn(text_bundle(
                        "Как играть".to_string(),
                        text_font(asset_server, 40.0),
                        Color::srgb(1.0, 0.82, 0.35),
                    ));
                    panel.spawn(text_bundle(
                        "← / → — идти\n↑ / Space — прыгнуть\nI — инвентарь\nTab — рюкзак\nM — карта мира\nB — книга рецептов\nE у бочки — варка сидра\nF рядом с зайкой — кормление\nE рядом с лошадью — уход и кормление\nH рядом с лошадью — езда верхом\nC — крафт инструментов\nQ — атака | G — рыбалка | Z/X — снасть/приманка\nЛКМ — рубка и добыча\nEsc — пауза".to_string(),
                        text_font(asset_server, 25.0),
                        Color::WHITE,
                    ));
                    panel.spawn(text_bundle(
                        "Собирайте яблоки и морковь, варите сидр и исследуйте мир.".to_string(),
                        text_font(asset_server, 21.0),
                        Color::srgb(0.85, 0.92, 1.0),
                    ));
                    spawn_menu_button(
                        panel,
                        asset_server,
                        MenuButtonAction::CloseHelp,
                        "Понятно",
                        Color::srgb(0.30, 0.45, 0.55),
                    );
                });
        });
}

fn set_help_visible(
    commands: &mut Commands,
    asset_server: &AssetServer,
    state: &mut MenuState,
    roots: &Query<Entity, With<MenuHelpRoot>>,
    visible: bool,
) {
    state.show_help = visible;
    for entity in roots.iter() {
        commands.entity(entity).despawn();
    }
    if visible {
        spawn_help(commands, asset_server);
    }
}

fn menu_input(
    mut commands: Commands,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    asset_server: Res<AssetServer>,
    mut state: ResMut<MenuState>,
    mut next_state: ResMut<NextState<GameState>>,
    help_roots: Query<Entity, With<MenuHelpRoot>>,
) {
    if keyboard_input.just_pressed(KeyCode::Escape) && state.show_help {
        set_help_visible(&mut commands, &asset_server, &mut state, &help_roots, false);
        return;
    }
    if keyboard_input.just_pressed(KeyCode::KeyH) {
        let visible = !state.show_help;
        set_help_visible(
            &mut commands,
            &asset_server,
            &mut state,
            &help_roots,
            visible,
        );
        return;
    }
    if !state.show_help
        && (keyboard_input.just_pressed(KeyCode::Enter)
            || keyboard_input.just_pressed(KeyCode::Space))
    {
        next_state.set(GameState::Playing);
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Кнопки меню используют Pressed API Bevy 0.20.
fn menu_button_interaction(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut interaction_query: Query<
        (&MenuButtonAction, Has<Pressed>),
        (With<Button>, Changed<Pressed>),
    >,
    mut state: ResMut<MenuState>,
    mut next_state: ResMut<NextState<GameState>>,
    help_roots: Query<Entity, With<MenuHelpRoot>>,
    mut app_exit: MessageWriter<AppExit>,
    audio: Res<GameAudio>,
    settings: Res<AudioSettings>,
) {
    for (action, pressed) in &mut interaction_query {
        if !pressed {
            continue;
        }
        play_game_sound(&mut commands, &audio, &settings, GameSound::Ui);
        match action {
            MenuButtonAction::Start => next_state.set(GameState::Playing),
            MenuButtonAction::Help => {
                let visible = !state.show_help;
                set_help_visible(
                    &mut commands,
                    &asset_server,
                    &mut state,
                    &help_roots,
                    visible,
                );
            }
            MenuButtonAction::CloseHelp => {
                set_help_visible(&mut commands, &asset_server, &mut state, &help_roots, false)
            }
            MenuButtonAction::Exit => {
                app_exit.write(AppExit::Success);
            }
        }
    }
}

fn cleanup_menu(mut commands: Commands, query: Query<Entity, With<MenuRoot>>) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
}
