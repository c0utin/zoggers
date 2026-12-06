# Zoggers

A [Bevy](https://bevyengine.org) 0.20 game that builds for desktop, Android, and iOS.

```
src/lib.rs        game code (shared by every platform)
src/main.rs       binary entry point (desktop, iOS)
assets/           runtime assets, bundled into the Android and iOS apps
mobile/android/   Gradle project (GameActivity) that loads libzoggers.so
mobile/ios/       Xcode project that builds the Rust binary via build_rust_deps.sh
.agents/setup     installs Rust, Android SDK/NDK, and JDK in an orb
```

## Desktop

```sh
cargo run
```

## Android

Needs the Android SDK, NDK, JDK 17+, and `cargo-ndk` (`.agents/setup` installs all of them).

```sh
rustup target add aarch64-linux-android
cargo ndk -t arm64-v8a -P 31 -o mobile/android/app/src/main/jniLibs build --release
cd mobile/android && ./gradlew assembleDebug
# APK: mobile/android/app/build/outputs/apk/debug/app-debug.apk
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

## iOS

Needs macOS with Xcode.

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cd mobile/ios
xcodebuild -project zoggers.xcodeproj -scheme zoggers -configuration Debug \
  -derivedDataPath build -destination 'generic/platform=iOS Simulator'
```

Xcode's build phase runs `build_rust_deps.sh`, which compiles the Rust binary for each target architecture. Set `DEVELOPMENT_TEAM` to sign for a device.
