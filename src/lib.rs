//! Zoggers: a Bevy app that runs on desktop, Android, and iOS.

use bevy::{
    input::touch::TouchPhase,
    prelude::*,
    window::{ScreenEdge, WindowMode},
    winit::WinitSettings,
};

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
        .add_systems(Startup, setup)
        .add_systems(Update, (spin, touch_rotate))
        .run();
}

#[derive(Component)]
struct Spinner;

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::default())),
        MeshMaterial3d(materials.add(Color::srgb(0.9, 0.4, 0.2))),
        Spinner,
    ));
    commands.spawn((
        PointLight {
            intensity: 1_000_000.0,
            // Shadows crash some Android devices: https://github.com/bevyengine/bevy/issues/8214
            #[cfg(not(target_os = "android"))]
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(4.0, 8.0, 4.0),
    ));
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 1.5, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
        // MSAA panics on some Android devices: https://github.com/bevyengine/bevy/issues/8229
        #[cfg(target_os = "android")]
        Msaa::Off,
    ));
}

fn spin(time: Res<Time>, mut cube: Single<&mut Transform, With<Spinner>>) {
    cube.rotate_y(time.delta_secs() * 0.5);
}

/// Drag with a finger to rotate the cube.
fn touch_rotate(
    mut touches: MessageReader<TouchInput>,
    mut last: Local<Option<Vec2>>,
    mut cube: Single<&mut Transform, With<Spinner>>,
) {
    for touch in touches.read() {
        match touch.phase {
            TouchPhase::Started => *last = Some(touch.position),
            TouchPhase::Moved => {
                if let Some(prev) = *last {
                    let delta = touch.position - prev;
                    cube.rotate_y(delta.x * 0.01);
                    cube.rotate_x(delta.y * 0.01);
                }
                *last = Some(touch.position);
            }
            TouchPhase::Ended | TouchPhase::Canceled => *last = None,
        }
    }
}
