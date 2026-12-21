use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::{ActivateOnPress, Button};

use crate::config::WorldConfig;
use crate::inventory::Inventory;
use crate::menu::GameState;
use crate::player::Player;

const MAP_WIDTH: f32 = 640.0;
const MAP_HEIGHT: f32 = 300.0;

pub struct GameUiPlugin;

impl Plugin for GameUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GameUiState>()
            .add_systems(OnEnter(GameState::Playing), reset_ui)
            .add_systems(OnEnter(GameState::Playing), spawn_controls_hint)
            .add_systems(OnExit(GameState::Playing), cleanup_ui)
            .add_systems(
                Update,
                (
                    game_ui_input,
                    close_panel_button_interaction,
                    update_panel_text,
                    update_map_marker,
                )
                    .chain()
                    .run_if(crate::menu::gameplay_active),
            );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelKind {
    Inventory,
    Backpack,
    Map,
}

#[derive(Resource, Default)]
pub struct GameUiState {
    pub active_panel: Option<PanelKind>,
}

#[derive(Component)]
struct ControlsHintRoot;

#[derive(Component)]
struct PanelRoot;

#[derive(Component)]
struct ClosePanelButton;

#[derive(Component)]
struct MapPlayerMarker;

#[derive(Debug, Clone, Copy)]
enum PanelTextKind {
    Inventory,
    Backpack,
}

#[derive(Component)]
struct PanelText(PanelTextKind);

fn reset_ui(mut state: ResMut<GameUiState>) {
    *state = GameUiState::default();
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

pub fn inventory_summary(inventory: &Inventory) -> String {
    let summary = format!(
        "Яблоки: {} | Морковь: {} | Виноград: {} | Сидр: {}\nДревесина: {} | Камень: {} | Палки: {}\nТопор: {} | Кирка: {}\n\nПредметов: {}\nЗанято слотов: {} / 9",
        inventory.apples,
        inventory.carrots,
        inventory.grapes,
        inventory.cider,
        inventory.wood,
        inventory.stone,
        inventory.sticks,
        if inventory.has_axe { "да" } else { "нет" },
        if inventory.has_pickaxe {
            "да"
        } else {
            "нет"
        },
        inventory.total_items(),
        inventory.used_slots()
    );
    let items = inventory
        .sorted_items()
        .into_iter()
        .map(|item| item.name())
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{summary}\nСено: {} | Сортировка O: {}\n{}",
        inventory.hay,
        inventory.sort_mode.name(),
        items
    )
}

pub fn backpack_summary(inventory: &Inventory) -> String {
    format!(
        "Рюкзак героя\n\nЯблоки: {} | Морковь: {} | Виноград: {} | Сидр: {}\nДревесина: {} | Камень: {} | Палки: {} | Сено: {}\nТопор: {} | Кирка: {}\n\nВсего находок: {}\nСлотов занято: {} / 9\n\nРубите деревья и добывайте камни инструментами.",
        inventory.apples,
        inventory.carrots,
        inventory.grapes,
        inventory.cider,
        inventory.wood,
        inventory.stone,
        inventory.sticks,
        inventory.hay,
        if inventory.has_axe { "да" } else { "нет" },
        if inventory.has_pickaxe {
            "да"
        } else {
            "нет"
        },
        inventory.total_items(),
        inventory.used_slots()
    )
}

/// Позиция метки в координатах UI-карты; мировая Y инвертирована для экрана.
pub fn map_marker_position(player: Vec2, config: &WorldConfig) -> Vec2 {
    let world = config.world_size();
    let x = (player.x + config.half_width()) / world.x * MAP_WIDTH - 12.0;
    let y = (world.y / 2.0 - player.y) / world.y * MAP_HEIGHT - 10.0;
    Vec2::new(
        x.clamp(0.0, MAP_WIDTH - 24.0),
        y.clamp(0.0, MAP_HEIGHT - 20.0),
    )
}

fn spawn_controls_hint(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(24.0),
                top: Val::Px(24.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::End,
                row_gap: Val::Px(6.0),
                ..default()
            },
            ControlsHintRoot,
        ))
        .with_children(|root| {
            root.spawn(text_bundle(
                "I — инвентарь | Tab — рюкзак | M — карта".to_string(),
                text_font(&asset_server, 20.0),
                Color::WHITE,
            ));
            root.spawn(text_bundle(
                "B — рецепты | F — зайка | E/H — лошадь | Esc — пауза".to_string(),
                text_font(&asset_server, 18.0),
                Color::srgb(0.9, 0.95, 1.0),
            ));
            root.spawn(text_bundle(
                "C — крафт | Q — атака | G — рыбалка | Z/X — снасть".to_string(),
                text_font(&asset_server, 18.0),
                Color::srgb(0.9, 0.95, 1.0),
            ));
        });
}

fn spawn_panel(
    commands: &mut Commands,
    asset_server: &AssetServer,
    kind: PanelKind,
    inventory: &Inventory,
) {
    let (title, icon_path) = match kind {
        PanelKind::Inventory => ("Инвентарь", "ui/inventory.png"),
        PanelKind::Backpack => ("Рюкзак", "ui/backpack.png"),
        PanelKind::Map => ("Карта мира", "ui/map.png"),
    };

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
            PanelRoot,
        ))
        .with_children(|overlay| {
            overlay
                .spawn((
                    Node {
                        width: Val::Px(760.0),
                        height: Val::Px(600.0),
                        padding: UiRect::all(Val::Px(28.0)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(16.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.13, 0.16, 0.20)),
                ))
                .with_children(|panel| {
                    panel
                        .spawn((Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(14.0),
                            ..default()
                        },))
                        .with_children(|header| {
                            header.spawn(image_bundle(asset_server.load(icon_path), 52.0, 52.0));
                            header.spawn(text_bundle(
                                title.to_string(),
                                text_font(asset_server, 38.0),
                                Color::srgb(1.0, 0.82, 0.35),
                            ));
                        });

                    match kind {
                        PanelKind::Inventory => {
                            spawn_inventory_content(panel, asset_server, inventory)
                        }
                        PanelKind::Backpack => {
                            spawn_backpack_content(panel, asset_server, inventory)
                        }
                        PanelKind::Map => spawn_map_content(panel, asset_server),
                    }

                    spawn_close_button(panel, asset_server);
                });
        });
}

fn spawn_inventory_content(
    parent: &mut ChildSpawnerCommands,
    asset_server: &AssetServer,
    inventory: &Inventory,
) {
    parent.spawn((
        text_bundle(
            inventory_summary(inventory),
            text_font(asset_server, 27.0),
            Color::WHITE,
        ),
        PanelText(PanelTextKind::Inventory),
    ));

    parent
        .spawn((Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(22.0),
            ..default()
        },))
        .with_children(|row| {
            for path in [
                "orchard/apple.png",
                "farm/carrot.png",
                "cider/cider_bottle.png",
            ] {
                row.spawn(image_bundle(asset_server.load(path), 48.0, 64.0));
            }
        });
    parent.spawn(text_bundle(
        "Яблоки, морковь, виноград и сидр хранятся здесь.".to_string(),
        text_font(asset_server, 22.0),
        Color::srgb(0.85, 0.92, 1.0),
    ));
}

fn spawn_backpack_content(
    parent: &mut ChildSpawnerCommands,
    asset_server: &AssetServer,
    inventory: &Inventory,
) {
    parent.spawn(image_bundle(
        asset_server.load("ui/backpack.png"),
        88.0,
        88.0,
    ));
    parent.spawn((
        text_bundle(
            backpack_summary(inventory),
            text_font(asset_server, 25.0),
            Color::WHITE,
        ),
        PanelText(PanelTextKind::Backpack),
    ));
}

fn spawn_map_label(
    parent: &mut ChildSpawnerCommands,
    asset_server: &AssetServer,
    text: &str,
    x: f32,
    y: f32,
) {
    parent.spawn((
        text_bundle(
            text.to_string(),
            text_font(asset_server, 17.0),
            Color::srgb(0.12, 0.20, 0.12),
        ),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(x),
            top: Val::Px(y),
            ..default()
        },
    ));
}

fn spawn_map_content(parent: &mut ChildSpawnerCommands, asset_server: &AssetServer) {
    parent
        .spawn((
            ImageNode::new(asset_server.load("ui/world_map.png")),
            Node {
                width: Val::Px(MAP_WIDTH),
                height: Val::Px(MAP_HEIGHT),
                ..default()
            },
        ))
        .with_children(|canvas| {
            canvas.spawn((
                ImageNode::new(asset_server.load("human/human_map_marker.png")),
                MapPlayerMarker,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px((MAP_WIDTH - 24.0) / 2.0),
                    top: Val::Px(MAP_HEIGHT - 30.0),
                    width: Val::Px(24.0),
                    height: Val::Px(20.0),
                    ..default()
                },
            ));
            spawn_map_label(canvas, asset_server, "САД", 72.0, 175.0);
            spawn_map_label(canvas, asset_server, "ГРЯДКИ", 260.0, 225.0);
            spawn_map_label(canvas, asset_server, "БОЧКА", 500.0, 105.0);
            spawn_map_label(canvas, asset_server, "СТАРТ", 300.0, 265.0);
        });
    parent.spawn(text_bundle(
        "Меткой отмечена текущая позиция героя. M или Esc — закрыть.".to_string(),
        text_font(asset_server, 21.0),
        Color::srgb(0.85, 0.92, 1.0),
    ));
}

fn spawn_close_button(parent: &mut ChildSpawnerCommands, asset_server: &AssetServer) {
    parent
        .spawn((
            Button,
            ActivateOnPress,
            Hovered::default(),
            button_node(190.0, 52.0),
            BackgroundColor(Color::srgb(0.35, 0.25, 0.20)),
            ClosePanelButton,
        ))
        .with_children(|button| {
            button.spawn(text_bundle(
                "Закрыть (Esc)".to_string(),
                text_font(asset_server, 22.0),
                Color::WHITE,
            ));
        });
}

fn despawn_panels(commands: &mut Commands, roots: &Query<Entity, With<PanelRoot>>) {
    for entity in roots.iter() {
        commands.entity(entity).despawn();
    }
}

fn game_ui_input(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    asset_server: Res<AssetServer>,
    inventory: Res<Inventory>,
    mut state: ResMut<GameUiState>,
    roots: Query<Entity, With<PanelRoot>>,
) {
    if keyboard.just_pressed(KeyCode::Escape) {
        state.active_panel = None;
        despawn_panels(&mut commands, &roots);
        return;
    }

    let requested = if keyboard.just_pressed(KeyCode::KeyI) {
        Some(PanelKind::Inventory)
    } else if keyboard.just_pressed(KeyCode::Tab) {
        Some(PanelKind::Backpack)
    } else if keyboard.just_pressed(KeyCode::KeyM) {
        Some(PanelKind::Map)
    } else {
        None
    };
    let Some(requested) = requested else {
        return;
    };

    let next = if state.active_panel == Some(requested) {
        None
    } else {
        Some(requested)
    };
    state.active_panel = next;
    despawn_panels(&mut commands, &roots);
    if let Some(kind) = next {
        spawn_panel(&mut commands, &asset_server, kind, &inventory);
    }
}

fn close_panel_button_interaction(
    mut commands: Commands,
    mut interaction_query: Query<Has<Pressed>, (With<ClosePanelButton>, Changed<Pressed>)>,
    mut state: ResMut<GameUiState>,
    roots: Query<Entity, With<PanelRoot>>,
) {
    for pressed in &mut interaction_query {
        if pressed {
            state.active_panel = None;
            despawn_panels(&mut commands, &roots);
        }
    }
}

fn update_panel_text(inventory: Res<Inventory>, mut query: Query<(&PanelText, &mut Text)>) {
    for (kind, mut text) in &mut query {
        text.0 = match kind.0 {
            PanelTextKind::Inventory => inventory_summary(&inventory),
            PanelTextKind::Backpack => backpack_summary(&inventory),
        };
    }
}

fn update_map_marker(
    config: Res<WorldConfig>,
    player_query: Query<&GlobalTransform, (With<Player>, Without<MapPlayerMarker>)>,
    mut marker_query: Query<&mut Node, (With<MapPlayerMarker>, Without<Player>)>,
) {
    let Ok(player) = player_query.single() else {
        return;
    };
    let position = map_marker_position(player.translation().truncate(), &config);
    for mut node in &mut marker_query {
        node.left = Val::Px(position.x);
        node.top = Val::Px(position.y);
    }
}

#[allow(clippy::type_complexity)] // UI root query намеренно объединяет два маркера.
fn cleanup_ui(
    mut commands: Commands,
    roots: Query<Entity, Or<(With<ControlsHintRoot>, With<PanelRoot>)>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}
