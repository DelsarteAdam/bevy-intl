//! The same screen twice, in the `pseudo` test language: on the left, fixed
//! sizes that only fit English; on the right, sizes that follow the text.
//!
//! ```sh
//! cargo run --example pseudo --features pseudo
//! ```
//!
//! 1: English, 2: French, 3: German, 4: pseudo. To start in another language,
//! and stay in it: `BEVY_INTL_LANG=en`.

use bevy::prelude::*;
use bevy_intl::{I18n, I18nConfig, I18nMode, I18nPlugin, I18nText, PSEUDO_LANG, PseudoConfig};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window { resolution: (900, 460).into(), ..default() }),
            ..default()
        }))
        .add_plugins(I18nPlugin::with_config(I18nConfig {
            messages_folder: "examples/messages".into(),
            default_lang: PSEUDO_LANG.into(),
            // Everything on; 1.25 also tries the taller lines of Thai or Korean.
            pseudo: PseudoConfig { line_height_scale: 1.0, ..default() },
            ..default()
        }))
        .add_systems(Startup, setup)
        .add_systems(Update, switch)
        .run();
}

fn switch(keys: Res<ButtonInput<KeyCode>>, mut i18n: ResMut<I18n>) {
    let wanted = [
        (KeyCode::Digit1, "en"),
        (KeyCode::Digit2, "fr"),
        (KeyCode::Digit3, "de"),
        (KeyCode::Digit4, PSEUDO_LANG),
    ];
    for (key, lang) in wanted {
        if keys.just_pressed(key) {
            i18n.set_lang(lang);
        }
    }
}

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands
        .spawn(Node { width: percent(100), column_gap: px(60), padding: UiRect::all(px(30)), ..default() })
        .with_children(|screen| {
            panel(screen, true);
            panel(screen, false);
        });
}

fn panel(screen: &mut ChildSpawnerCommands, fixed: bool) {
    let text = |key: &str, size: f32| (I18nText::new("ui", key), font(size));
    screen
        .spawn(Node { width: px(360), flex_direction: FlexDirection::Column, row_gap: px(12), ..default() })
        .with_children(|panel| {
            panel.spawn(text("title", 30.0));
            for key in ["new_game", "graphics", "save", "new_text"] {
                let size = if fixed {
                    Node { width: px(130), height: px(34), overflow: Overflow::clip(), ..default() }
                } else {
                    Node { min_width: px(130), align_self: AlignSelf::Start, ..default() }
                };
                let button = Node { padding: UiRect::axes(px(10), px(5)), ..size };
                panel.spawn((button, BackgroundColor(Color::srgb(0.2, 0.3, 0.45)))).with_child(text(key, 18.0));
            }
            let lives = I18nText {
                file: "ui".into(),
                key: "lives".into(),
                mode: I18nMode::Plural(3),
            };
            panel.spawn((lives, font(18.0)));
            let height = if fixed { px(24) } else { Val::Auto };
            panel
                .spawn((
                    Node { height, overflow: Overflow::clip(), ..default() },
                    BackgroundColor(Color::srgb(0.25, 0.25, 0.25)),
                ))
                .with_child(text("help", 18.0));
            // Not in the translations: the one text without brackets.
            panel.spawn((Text::new("Hard-coded"), font(18.0)));
        });
}

/// A font of the system: the default one of Bevy has no accents.
fn font(size: f32) -> TextFont {
    TextFont { font: FontSource::sans_serif(), font_size: FontSize::Px(size), ..default() }
}
