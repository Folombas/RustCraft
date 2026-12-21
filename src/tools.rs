use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::{ActivateOnPress, Button};

use crate::audio::{Sound, SoundEffects, play_sound};
use crate::inventory::{Inventory, Tool};
use crate::menu::GameState;

pub struct ToolPlugin;

impl Plugin for ToolPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ToolState>()
            .init_resource::<CraftingState>()
            .add_systems(OnEnter(GameState::Playing), reset_tools)
            .add_systems(OnEnter(GameState::Playing), spawn_hotbar)
            .add_systems(OnExit(GameState::Playing), cleanup_tools)
            .add_systems(
                Update,
                (
                    tool_input,
                    crafting_input,
                    craft_button_interaction,
                    close_crafting_button_interaction,
                    update_hotbar_selection,
                    update_hotbar_text,
                    update_crafting_text,
                )
                    .chain()
                    .run_if(in_state(GameState::Playing)),
            );
    }
}

#[derive(Resource, Debug, Clone, Copy)]
pub struct ToolState {
    pub selected: Tool,
}

impl Default for ToolState {
    fn default() -> Self {
        Self {
            selected: Tool::Hands,
        }
    }
}

#[derive(Resource, Debug, Clone)]
pub struct CraftingState {
    pub is_open: bool,
    pub message: String,
}

impl Default for CraftingState {
    fn default() -> Self {
        Self {
            is_open: false,
            message: "Соберите палки и камни, затем изготовьте инструменты.".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftRecipe {
    Axe,
    Pickaxe,
}

#[derive(Component)]
struct HotbarRoot;

#[derive(Component)]
struct CraftingRoot;

#[derive(Component)]
struct CloseCraftingButton;

#[derive(Component)]
struct CraftingStatus;

#[derive(Debug, Clone, Copy)]
enum HotbarKind {
    Tool(Tool),
    Sticks,
    Wood,
    Stone,
}

#[derive(Component)]
struct HotbarSlot(HotbarKind);

#[derive(Component)]
struct HotbarText(HotbarKind);

#[derive(Component)]
struct CraftButton(CraftRecipe);

#[derive(Component)]
struct CraftRecipeText(CraftRecipe);

fn reset_tools(mut tools: ResMut<ToolState>, mut crafting: ResMut<CraftingState>) {
    *tools = ToolState::default();
    *crafting = CraftingState::default();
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

fn spawn_hotbar(mut commands: Commands, asset_server: Res<AssetServer>) {
    let kinds = [
        HotbarKind::Tool(Tool::Hands),
        HotbarKind::Tool(Tool::Axe),
        HotbarKind::Tool(Tool::Pickaxe),
        HotbarKind::Sticks,
        HotbarKind::Wood,
        HotbarKind::Stone,
    ];
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(20.0),
                left: Val::Px(0.0),
                width: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
            HotbarRoot,
        ))
        .with_children(|root| {
            root.spawn((Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(8.0),
                ..default()
            },))
                .with_children(|row| {
                    for (index, kind) in kinds.into_iter().enumerate() {
                        row.spawn((
                            HotbarSlot(kind),
                            Node {
                                width: Val::Px(66.0),
                                height: Val::Px(76.0),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                row_gap: Val::Px(2.0),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.12, 0.14, 0.18)),
                        ))
                        .with_children(|slot| {
                            let (icon, label) = match kind {
                                HotbarKind::Tool(Tool::Hands) => (None, "Руки"),
                                HotbarKind::Tool(Tool::Axe) => (Some("tools/axe.png"), "Топор"),
                                HotbarKind::Tool(Tool::Pickaxe) => {
                                    (Some("tools/pickaxe.png"), "Кирка")
                                }
                                HotbarKind::Sticks => (Some("resources/stick.png"), "Палки"),
                                HotbarKind::Wood => (Some("resources/log.png"), "Дерево"),
                                HotbarKind::Stone => (Some("resources/rock_small.png"), "Камень"),
                            };
                            if let Some(path) = icon {
                                slot.spawn(image_bundle(asset_server.load(path), 38.0, 38.0));
                            } else {
                                slot.spawn(text_bundle(
                                    "Руки".to_string(),
                                    text_font(&asset_server, 16.0),
                                    Color::WHITE,
                                ));
                            }
                            slot.spawn((
                                Text::new(label.to_string()),
                                text_font(&asset_server, 15.0),
                                TextColor(Color::WHITE),
                                HotbarText(kind),
                            ));
                            if matches!(kind, HotbarKind::Tool(_)) {
                                slot.spawn(text_bundle(
                                    (index + 1).to_string(),
                                    text_font(&asset_server, 13.0),
                                    Color::srgb(0.75, 0.80, 0.85),
                                ));
                            }
                        });
                    }
                });
        });
}

fn tool_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    inventory: Res<Inventory>,
    mut tools: ResMut<ToolState>,
    mut crafting: ResMut<CraftingState>,
) {
    if keyboard.just_pressed(KeyCode::Digit1) {
        tools.selected = Tool::Hands;
    } else if keyboard.just_pressed(KeyCode::Digit2) {
        if inventory.has_axe {
            tools.selected = Tool::Axe;
        } else {
            crafting.message = "Сначала изготовьте топор в меню C.".to_string();
        }
    } else if keyboard.just_pressed(KeyCode::Digit3) {
        if inventory.has_pickaxe {
            tools.selected = Tool::Pickaxe;
        } else {
            crafting.message = "Сначала изготовьте кирку в меню C.".to_string();
        }
    }
}

fn recipe_text(recipe: CraftRecipe, inventory: &Inventory) -> String {
    match recipe {
        CraftRecipe::Axe => format!(
            "Топор\nПалки: {}/{} | Камень: {}/{}\n{}",
            inventory.sticks,
            Inventory::AXE_STICKS,
            inventory.stone,
            Inventory::AXE_STONE,
            if inventory.has_axe {
                "Уже изготовлен"
            } else {
                "Нужен для рубки деревьев"
            }
        ),
        CraftRecipe::Pickaxe => format!(
            "Кирка\nПалки: {}/{} | Камень: {}/{}\n{}",
            inventory.sticks,
            Inventory::PICKAXE_STICKS,
            inventory.stone,
            Inventory::PICKAXE_STONE,
            if inventory.has_pickaxe {
                "Уже изготовлена"
            } else {
                "Нужна для больших камней"
            }
        ),
    }
}

fn spawn_recipe_row(
    parent: &mut ChildSpawnerCommands,
    asset_server: &AssetServer,
    inventory: &Inventory,
    recipe: CraftRecipe,
) {
    let (icon, button_label) = match recipe {
        CraftRecipe::Axe => ("tools/axe.png", "Сделать топор"),
        CraftRecipe::Pickaxe => ("tools/pickaxe.png", "Сделать кирку"),
    };
    parent
        .spawn((Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(16.0),
            ..default()
        },))
        .with_children(|row| {
            row.spawn(image_bundle(asset_server.load(icon), 56.0, 56.0));
            row.spawn((
                Text::new(recipe_text(recipe, inventory)),
                text_font(asset_server, 22.0),
                TextColor(Color::WHITE),
                CraftRecipeText(recipe),
            ));
            row.spawn((
                Button,
                ActivateOnPress,
                Hovered::default(),
                CraftButton(recipe),
                button_node(210.0, 52.0),
                BackgroundColor(Color::srgb(0.30, 0.50, 0.28)),
            ))
            .with_children(|button| {
                button.spawn(text_bundle(
                    button_label.to_string(),
                    text_font(asset_server, 20.0),
                    Color::WHITE,
                ));
            });
        });
}

fn spawn_crafting_panel(
    commands: &mut Commands,
    asset_server: &AssetServer,
    inventory: &Inventory,
    state: &CraftingState,
) {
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
            CraftingRoot,
        ))
        .with_children(|overlay| {
            overlay
                .spawn((
                    Node {
                        width: Val::Px(820.0),
                        height: Val::Px(590.0),
                        padding: UiRect::all(Val::Px(28.0)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(18.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.13, 0.16, 0.20)),
                ))
                .with_children(|panel| {
                    panel.spawn(text_bundle(
                        "Крафт инструментов".to_string(),
                        text_font(asset_server, 38.0),
                        Color::srgb(1.0, 0.82, 0.35),
                    ));
                    spawn_recipe_row(panel, asset_server, inventory, CraftRecipe::Axe);
                    spawn_recipe_row(panel, asset_server, inventory, CraftRecipe::Pickaxe);
                    panel.spawn((
                        text_bundle(
                            state.message.clone(),
                            text_font(asset_server, 21.0),
                            Color::srgb(1.0, 0.85, 0.45),
                        ),
                        CraftingStatus,
                    ));
                    panel
                        .spawn((
                            Button,
                            ActivateOnPress,
                            Hovered::default(),
                            CloseCraftingButton,
                            button_node(190.0, 52.0),
                            BackgroundColor(Color::srgb(0.35, 0.25, 0.20)),
                        ))
                        .with_children(|button| {
                            button.spawn(text_bundle(
                                "Закрыть (C)".to_string(),
                                text_font(asset_server, 22.0),
                                Color::WHITE,
                            ));
                        });
                });
        });
}

fn despawn_crafting(commands: &mut Commands, roots: &Query<Entity, With<CraftingRoot>>) {
    for entity in roots.iter() {
        commands.entity(entity).despawn();
    }
}

fn crafting_input(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    asset_server: Res<AssetServer>,
    inventory: Res<Inventory>,
    mut state: ResMut<CraftingState>,
    roots: Query<Entity, With<CraftingRoot>>,
) {
    if keyboard.just_pressed(KeyCode::Escape) && state.is_open {
        state.is_open = false;
        despawn_crafting(&mut commands, &roots);
        return;
    }
    if !keyboard.just_pressed(KeyCode::KeyC) {
        return;
    }
    state.is_open = !state.is_open;
    despawn_crafting(&mut commands, &roots);
    if state.is_open {
        spawn_crafting_panel(&mut commands, &asset_server, &inventory, &state);
    }
}

#[allow(clippy::type_complexity)] // Кнопки крафта используют Pressed API Bevy 0.20.
fn craft_button_interaction(
    mut commands: Commands,
    sounds: Res<SoundEffects>,
    mut interaction_query: Query<(&CraftButton, Has<Pressed>), (With<Button>, Changed<Pressed>)>,
    mut inventory: ResMut<Inventory>,
    mut state: ResMut<CraftingState>,
) {
    for (recipe, pressed) in &mut interaction_query {
        if !pressed {
            continue;
        }
        let crafted = match recipe.0 {
            CraftRecipe::Axe => inventory.craft_axe(),
            CraftRecipe::Pickaxe => inventory.craft_pickaxe(),
        };
        if crafted {
            play_sound(&mut commands, &sounds, Sound::Craft);
            state.message = match recipe.0 {
                CraftRecipe::Axe => "Топор готов! Выберите его клавишей 2.".to_string(),
                CraftRecipe::Pickaxe => "Кирка готова! Выберите её клавишей 3.".to_string(),
            };
        } else {
            state.message = "Не хватает ресурсов или инструмент уже изготовлен.".to_string();
        }
    }
}

fn close_crafting_button_interaction(
    mut commands: Commands,
    mut interaction_query: Query<Has<Pressed>, (With<CloseCraftingButton>, Changed<Pressed>)>,
    mut state: ResMut<CraftingState>,
    roots: Query<Entity, With<CraftingRoot>>,
) {
    for pressed in &mut interaction_query {
        if pressed {
            state.is_open = false;
            despawn_crafting(&mut commands, &roots);
        }
    }
}

fn update_hotbar_selection(
    tools: Res<ToolState>,
    inventory: Res<Inventory>,
    mut query: Query<(&HotbarSlot, &mut BackgroundColor)>,
) {
    for (slot, mut color) in &mut query {
        let selected = match slot.0 {
            HotbarKind::Tool(tool) => tools.selected == tool,
            _ => false,
        };
        let owned = match slot.0 {
            HotbarKind::Tool(Tool::Axe) => inventory.has_axe,
            HotbarKind::Tool(Tool::Pickaxe) => inventory.has_pickaxe,
            _ => true,
        };
        *color = BackgroundColor(if selected {
            Color::srgb(0.95, 0.72, 0.25)
        } else if owned {
            Color::srgb(0.12, 0.14, 0.18)
        } else {
            Color::srgb(0.20, 0.20, 0.22)
        });
    }
}

fn update_hotbar_text(inventory: Res<Inventory>, mut query: Query<(&HotbarText, &mut Text)>) {
    for (kind, mut text) in &mut query {
        text.0 = match kind.0 {
            HotbarKind::Tool(Tool::Hands) => "Руки".to_string(),
            HotbarKind::Tool(Tool::Axe) => if inventory.has_axe {
                "Топор"
            } else {
                "—"
            }
            .to_string(),
            HotbarKind::Tool(Tool::Pickaxe) => if inventory.has_pickaxe {
                "Кирка"
            } else {
                "—"
            }
            .to_string(),
            HotbarKind::Sticks => inventory.sticks.to_string(),
            HotbarKind::Wood => inventory.wood.to_string(),
            HotbarKind::Stone => inventory.stone.to_string(),
        };
    }
}

fn update_crafting_text(
    inventory: Res<Inventory>,
    state: Res<CraftingState>,
    mut recipe_query: Query<(&CraftRecipeText, &mut Text), Without<CraftingStatus>>,
    mut status_query: Query<&mut Text, (With<CraftingStatus>, Without<CraftRecipeText>)>,
) {
    for (recipe, mut text) in &mut recipe_query {
        text.0 = recipe_text(recipe.0, &inventory);
    }
    for mut text in &mut status_query {
        text.0 = state.message.clone();
    }
}

#[allow(clippy::type_complexity)]
fn cleanup_tools(
    mut commands: Commands,
    roots: Query<Entity, Or<(With<HotbarRoot>, With<CraftingRoot>)>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}
