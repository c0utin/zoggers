//! Zoggers: a Bevy app that runs on desktop, Android, and iOS.
//!
//! This is the rules prototype: rectangles and text, no sprites. The rules themselves live in the
//! `zoggers-rules` crate; `game` turns taps into rule calls and `view` draws the result.

mod game;
mod view;

use bevy::{
    prelude::*,
    ui_widgets::Activate,
    window::{PrimaryWindow, ScreenEdge, WindowMode},
    winit::WinitSettings,
};

use game::{Action, Game};

/// Entry point. `bevy_main` generates the Android boilerplate; `main.rs` calls it on iOS and desktop.
#[bevy_main]
pub fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Zoggers".into(),
                resizable: !cfg!(any(target_os = "android", target_os = "ios")),
                mode: if cfg!(any(target_os = "android", target_os = "ios")) {
                    WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
                } else {
                    WindowMode::Windowed
                },
                // iOS only
                prefers_home_indicator_hidden: true,
                prefers_status_bar_hidden: true,
                preferred_screen_edges_deferring_system_gestures: ScreenEdge::Bottom,
                ..default()
            }),
            ..default()
        }))
        .insert_resource(WinitSettings::mobile())
        .insert_resource(Game::new(seed()))
        .add_systems(Startup, setup)
        .add_systems(Update, fit_ui)
        .add_systems(
            Update,
            (playback, view::redraw, view::load_portraits).chain(),
        )
        .add_observer(on_activate)
        .run();
}

/// The seed of the first run: `ZOGGERS_SEED` to replay a run, otherwise the clock.
fn seed() -> u64 {
    std::env::var("ZOGGERS_SEED")
        .ok()
        .and_then(|seed| seed.parse().ok())
        .unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_secs() % 100_000)
        })
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        // MSAA panics on some Android devices: https://github.com/bevyengine/bevy/issues/8229
        #[cfg(target_os = "android")]
        Msaa::Off,
    ));
}

/// The size the screens are laid out for. Smaller windows, such as a phone, scale the whole UI
/// down so it fits; larger ones keep it at its natural size.
const DESIGN_SIZE: Vec2 = Vec2::new(1280.0, 720.0);

fn fit_ui(
    windows: Query<&Window, (With<PrimaryWindow>, Changed<Window>)>,
    mut scale: ResMut<UiScale>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    // Measure the long and short sides, so a portrait window fits the layout too.
    let (width, height) = (window.width(), window.height());
    let (long, short) = (width.max(height), width.min(height));
    let fit = (long / DESIGN_SIZE.x)
        .min(short / DESIGN_SIZE.y)
        .clamp(0.3, 1.0);
    if (scale.0 - fit).abs() > 0.01 {
        scale.0 = fit;
    }
}

/// Seconds between playback steps of the auto-battle.
const STEP_SECONDS: f32 = 0.55;

/// Advances the auto-battle on a timer. Reads the game without marking it changed, so the
/// screen is only rebuilt when a step actually happens.
fn playback(time: Res<Time>, mut since: Local<f32>, mut game: ResMut<Game>) {
    if !game.wants_tick() {
        *since = 0.0;
        return;
    }
    *since += time.delta_secs();
    if *since >= STEP_SECONDS {
        *since = 0.0;
        game.tick();
    }
}

/// Every button carries the [`Action`] it performs.
fn on_activate(activate: On<Activate>, actions: Query<&Action>, mut game: ResMut<Game>) {
    if let Ok(&action) = actions.get(activate.entity) {
        game.act(action);
    }
}
