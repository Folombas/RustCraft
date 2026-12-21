use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::{ActivateOnPress, Button};

use crate::config::WorldConfig;
use crate::inventory::Inventory;
use crate::layers;
use crate::menu::GameState;
use crate::player::Player;
use crate::terrain;

pub const BREW_DURATION_SECONDS: f32 = 6.0;
const STATION_INTERACTION_RADIUS: f32 = 140.0;

pub struct CiderPlugin;

impl Plugin for CiderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RecipeBookState>()
            .init_resource::<BrewingState>()
            .add_systems(OnEnter(GameState::Playing), reset_gameplay)
            .add_systems(OnEnter(GameState::Playing), spawn_hud)
            .add_systems(OnExit(GameState::Playing), cleanup_ui)
            .add_systems(
                Update,
                (
                    update_proximity,
                    recipe_book_input,
                    brew_button_interaction,
                    close_button_interaction,
                    update_brewing,
                    update_hud,
                    update_book_status,
                )
                    .chain()
                    .run_if(crate::menu::gameplay_active),
            );
    }
}

#[derive(Component)]
pub struct CiderStation;

#[derive(Component)]
struct HudRoot;

#[derive(Component)]
struct HudText;

#[derive(Component)]
struct RecipeBookRoot;

#[derive(Component)]
struct RecipeBookStatus;

#[derive(Component)]
struct BrewButton;

#[derive(Component)]
struct CloseBookButton;

#[derive(Resource)]
pub struct RecipeBookState {
    pub is_open: bool,
    pub near_station: bool,
    pub message: String,
}

impl Default for RecipeBookState {
    fn default() -> Self {
        Self {
            is_open: false,
            near_station: false,
            message: "Откройте книгу клавишей B.".to_string(),
        }
    }
}

#[derive(Resource, Default)]
pub struct BrewingState {
    active: bool,
    remaining: f32,
}

impl BrewingState {
    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn remaining(&self) -> f32 {
        self.remaining
    }

    fn start(&mut self) {
        self.active = true;
        self.remaining = BREW_DURATION_SECONDS;
    }

    /// Возвращает true в кадр завершения варки.
    pub fn tick(&mut self, delta_seconds: f32) -> bool {
        if !self.active {
            return false;
        }
        self.remaining = (self.remaining - delta_seconds).max(0.0);
        if self.remaining > 0.0 {
            return false;
        }
        self.active = false;
        true
    }
}

pub fn spawn_cider_station(
    commands: &mut Commands,
    asset_server: &AssetServer,
    config: &WorldConfig,
    level_root: Entity,
) {
    let barrel_size = Vec2::new(96.0, 70.0);
    commands.spawn((
        CiderStation,
        Sprite {
            image: asset_server.load("cider/barrel.png"),
            custom_size: Some(barrel_size),
            ..default()
        },
        Transform::from_xyz(
            180.0,
            terrain::terrain_height(config, 180.0) + barrel_size.y / 2.0,
            layers::STATION,
        ),
        Visibility::default(),
        InheritedVisibility::default(),
        ViewVisibility::default(),
        ChildOf(level_root),
    ));
}

fn reset_gameplay(
    mut inventory: ResMut<Inventory>,
    mut brewing: ResMut<BrewingState>,
    mut book: ResMut<RecipeBookState>,
) {
    *inventory = Inventory::default();
    crate::fishing::give_starter_kit(&mut inventory);
    *brewing = BrewingState::default();
    *book = RecipeBookState::default();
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

fn image_bundle(image: Handle<Image>, width: f32, height: f32) -> impl Bundle {
    (
        ImageNode::new(image),
        Node {
            width: Val::Px(width),
            height: Val::Px(height),
            ..default()
        },
    )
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

fn spawn_hud(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(24.0),
                top: Val::Px(24.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                ..default()
            },
            HudRoot,
        ))
        .with_children(|root| {
            root.spawn((
                text_bundle(
                    "Яблоки: 0 | Морковь: 0 | Сидр: 0".to_string(),
                    text_font(&asset_server, 28.0),
                    Color::WHITE,
                ),
                HudText,
            ));
            root.spawn(text_bundle(
                "I — инвентарь | B — рецепты | E — бочка".to_string(),
                text_font(&asset_server, 20.0),
                Color::srgb(0.9, 0.95, 1.0),
            ));
        });
}

fn spawn_recipe_book(commands: &mut Commands, asset_server: &AssetServer, state: &RecipeBookState) {
    let apple = asset_server.load("orchard/apple.png");
    let barrel = asset_server.load("cider/barrel.png");
    let bottle = asset_server.load("cider/cider_bottle.png");
    let book = asset_server.load("cider/recipe_book.png");

    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.03, 0.08, 0.72)),
            RecipeBookRoot,
        ))
        .with_children(|overlay| {
            overlay
                .spawn((
                    Node {
                        width: Val::Px(780.0),
                        height: Val::Px(570.0),
                        padding: UiRect::all(Val::Px(28.0)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(18.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.16, 0.12, 0.09)),
                ))
                .with_children(|panel| {
                    panel.spawn(text_bundle(
                        "Книга рецептов".to_string(),
                        text_font(asset_server, 38.0),
                        Color::srgb(1.0, 0.82, 0.35),
                    ));
                    panel.spawn(image_bundle(book, 104.0, 64.0));
                    panel.spawn(text_bundle(
                        "Яблочный сидр".to_string(),
                        text_font(asset_server, 30.0),
                        Color::WHITE,
                    ));

                    // Схема рецепта: три иконки яблока, бочка и готовая бутылка.
                    panel
                        .spawn((Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(14.0),
                            ..default()
                        },))
                        .with_children(|row| {
                            for _ in 0..Inventory::APPLES_PER_CIDER {
                                row.spawn(image_bundle(apple.clone(), 44.0, 44.0));
                            }
                            row.spawn(text_bundle(
                                "+".to_string(),
                                text_font(asset_server, 30.0),
                                Color::WHITE,
                            ));
                            row.spawn(image_bundle(barrel, 76.0, 56.0));
                            row.spawn(text_bundle(
                                "→".to_string(),
                                text_font(asset_server, 30.0),
                                Color::WHITE,
                            ));
                            row.spawn(image_bundle(bottle, 34.0, 72.0));
                        });
                    panel.spawn(text_bundle(
                        "3 спелых яблока + бочка → 1 бутылка сидра".to_string(),
                        text_font(asset_server, 23.0),
                        Color::srgb(0.95, 0.9, 0.75),
                    ));
                    panel.spawn(text_bundle(
                        "Соберите яблоки, подойдите к бочке и нажмите E.\nВарка займёт 6 секунд."
                            .to_string(),
                        text_font(asset_server, 22.0),
                        Color::WHITE,
                    ));
                    panel.spawn((
                        text_bundle(
                            state.message.clone(),
                            text_font(asset_server, 22.0),
                            Color::srgb(1.0, 0.85, 0.45),
                        ),
                        RecipeBookStatus,
                    ));

                    panel
                        .spawn((Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(18.0),
                            ..default()
                        },))
                        .with_children(|row| {
                            row.spawn((
                                Button,
                                ActivateOnPress,
                                Hovered::default(),
                                button_node(250.0, 56.0),
                                BackgroundColor(Color::srgb(0.35, 0.55, 0.25)),
                                BrewButton,
                            ))
                            .with_children(|button| {
                                button.spawn(text_bundle(
                                    "Сварить сидр".to_string(),
                                    text_font(asset_server, 24.0),
                                    Color::WHITE,
                                ));
                            });
                            row.spawn((
                                Button,
                                ActivateOnPress,
                                Hovered::default(),
                                button_node(180.0, 56.0),
                                BackgroundColor(Color::srgb(0.35, 0.25, 0.2)),
                                CloseBookButton,
                            ))
                            .with_children(|button| {
                                button.spawn(text_bundle(
                                    "Закрыть".to_string(),
                                    text_font(asset_server, 24.0),
                                    Color::WHITE,
                                ));
                            });
                        });
                });
        });
}

fn despawn_recipe_book(commands: &mut Commands, query: &Query<Entity, With<RecipeBookRoot>>) {
    for entity in query.iter() {
        commands.entity(entity).despawn();
    }
}

fn update_proximity(
    player_query: Query<&GlobalTransform, With<Player>>,
    station_query: Query<&GlobalTransform, With<CiderStation>>,
    mut book: ResMut<RecipeBookState>,
) {
    let (Ok(player), Ok(station)) = (player_query.single(), station_query.single()) else {
        book.near_station = false;
        return;
    };
    book.near_station = player
        .translation()
        .truncate()
        .distance(station.translation().truncate())
        <= STATION_INTERACTION_RADIUS;
}

fn recipe_book_input(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    asset_server: Res<AssetServer>,
    inventory: Res<Inventory>,
    mut book: ResMut<RecipeBookState>,
    roots: Query<Entity, With<RecipeBookRoot>>,
) {
    let toggle = keyboard.just_pressed(KeyCode::KeyB)
        || (keyboard.just_pressed(KeyCode::KeyE) && book.near_station);
    let close = keyboard.just_pressed(KeyCode::Escape) || (toggle && book.is_open);

    if close {
        book.is_open = false;
        despawn_recipe_book(&mut commands, &roots);
        return;
    }
    if !toggle {
        return;
    }

    book.is_open = true;
    book.message = if !book.near_station {
        "Подойдите к бочке, чтобы сварить сидр.".to_string()
    } else if inventory.can_brew_cider() {
        "Нажмите «Сварить сидр».".to_string()
    } else {
        format!(
            "Нужно ещё {} яблока(а).",
            Inventory::APPLES_PER_CIDER - inventory.apples
        )
    };
    spawn_recipe_book(&mut commands, &asset_server, &book);
}

fn brew_button_interaction(
    mut interaction_query: Query<Has<Pressed>, (With<BrewButton>, Changed<Pressed>)>,
    mut inventory: ResMut<Inventory>,
    mut brewing: ResMut<BrewingState>,
    mut book: ResMut<RecipeBookState>,
) {
    for pressed in &mut interaction_query {
        if !pressed {
            continue;
        }
        book.message = match try_start_brew(&mut inventory, &mut brewing, book.near_station) {
            Ok(()) => "Сидр варится 6 секунд.".to_string(),
            Err(message) => message.to_string(),
        };
    }
}

fn close_button_interaction(
    mut commands: Commands,
    mut interaction_query: Query<Has<Pressed>, (With<CloseBookButton>, Changed<Pressed>)>,
    mut book: ResMut<RecipeBookState>,
    roots: Query<Entity, With<RecipeBookRoot>>,
) {
    for pressed in &mut interaction_query {
        if pressed {
            book.is_open = false;
            despawn_recipe_book(&mut commands, &roots);
        }
    }
}

pub(crate) fn try_start_brew(
    inventory: &mut Inventory,
    brewing: &mut BrewingState,
    near_station: bool,
) -> Result<(), &'static str> {
    if !near_station {
        return Err("Сначала подойдите к бочке.");
    }
    if brewing.active {
        return Err("Сидр уже варится.");
    }
    if !inventory.consume_cider_ingredients() {
        return Err("Для сидра нужно 3 спелых яблока.");
    }
    brewing.start();
    Ok(())
}

fn update_brewing(
    time: Res<Time>,
    mut brewing: ResMut<BrewingState>,
    mut inventory: ResMut<Inventory>,
    mut book: ResMut<RecipeBookState>,
) {
    if brewing.tick(time.delta_secs()) {
        inventory.add_cider();
        book.message = "Сидр готов! Загляните в инвентарь.".to_string();
    }
}

fn update_hud(
    inventory: Res<Inventory>,
    brewing: Res<BrewingState>,
    mut query: Query<&mut Text, (With<HudText>, Without<RecipeBookStatus>)>,
) {
    for mut text in &mut query {
        let brewing_text = if brewing.is_active() {
            format!("\nВарка: {:.1} с", brewing.remaining())
        } else {
            String::new()
        };
        text.0 = format!(
            "Яблоки: {} | Морковь: {} | Сидр: {}{}",
            inventory.apples, inventory.carrots, inventory.cider, brewing_text
        );
    }
}

fn update_book_status(
    book: Res<RecipeBookState>,
    mut query: Query<&mut Text, (With<RecipeBookStatus>, Without<HudText>)>,
) {
    for mut text in &mut query {
        text.0 = book.message.clone();
    }
}

#[allow(clippy::type_complexity)] // Два корня UI намеренно объединены одним запросом.
fn cleanup_ui(
    mut commands: Commands,
    roots: Query<Entity, Or<(With<HudRoot>, With<RecipeBookRoot>)>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}
