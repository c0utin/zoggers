# Zoggers

A [Bevy](https://bevyengine.org) 0.20 game that builds for desktop, Android, and iOS.

It is currently a rules prototype: a tactical take on the 2013 card battler *Heroes of Camelot*,
drawn with rectangles and text so the rules can be tested before any art exists.

```
rules/            the game rules: pure Rust, no Bevy (heroes, battle, run, bots)
rules/examples/   lab.rs: simulates thousands of battles to test design questions
src/lib.rs        app entry point (shared by every platform)
src/game.rs       turns taps into rule calls
src/view.rs       draws the game with rectangles and text
src/main.rs       binary entry point (desktop, iOS)
assets/           runtime assets, bundled into the Android and iOS apps
mobile/android/   Gradle project (GameActivity) that loads libzoggers.so
mobile/ios/       Xcode project that builds the Rust binary via build_rust_deps.sh
.agents/setup     installs Rust, Android SDK/NDK, and JDK in an orb
```

## Desktop

```sh
cargo run
ZOGGERS_SEED=7 cargo run   # replay the same run
```

## The rules in one minute

Battles play themselves by default. Each round every hero uses its skill when there is mana for
it and otherwise attacks, revealed step by step. The battle pauses only for a big moment: a boss
charging or firing, or a hero about to fall when a different choice would save them. At a pause
you pick one of up to three choices, each showing what it will cost before you commit. The
"Battle:" button at the top switches to full control, where you give every order yourself.

- Draft four heroes, then cross three regions. Each region is a Skirmish, then a choice of
  Battle, Elite, or Shrine, then a Champion. Morgana is the last Champion.
- Every Champion has a curse, shown on the map from the start, such as "Cunning heroes have x0.5
  Fury". You can skip a Skirmish: you still gain its level and keep your HP, and take a token
  (free rerolls, an extra relic offer, a free scroll, or 6 gold) instead of its gold and shop.
- Each side fields four heroes in two lanes, each with a front and a back slot.
- Before each fight the formation screen previews round 1 with your line-up: whom each hero
  hits, who targets your heroes, what the round costs, and who will likely draw Excalibur. It
  never shows who wins.
- Heroes attack on their own, at the first enemy in their lane. Where a hero stands decides whom
  it hits and who hits it.
- Each round you get 3 mana (6 at most) to spend on skills and on swapping two of your slots.
- Enemies show what they will do before you act, and health bars show in red what the round will
  cost if you end the turn now.
- Every hit is Might x Fury, like Balatro's Chips x Mult, and the battle log shows both:
  "Nimue takes 11 [7 x 1.5]". Might is ATK times the skill's percentage, plus flat relic bonuses.
  Fury is every multiplier together: virtue, row, synergy, relics, curses.
- Valor beats Cunning, Cunning beats Faith, Faith beats Valor: x1.5 Fury one way, x0.75 the other.
- Two heroes of the same family switch on its synergy; all three make it stronger.
- You start with 6 gold. Each won fight pays gold (3 for a Skirmish, 4 for a Battle, 6 for a
  Champion, 7 for an Elite), plus 1 gold of interest per 3 held, up to 4. The shop that follows
  sells heroes (4 gold), relics, and one scroll (3 gold). Relics are run-long items that bend the
  rules, like Balatro's Jokers. You hold up to 5; Merlin's Mirror copies the relic to its right,
  so their order matters. A scroll changes one hero for the run: a new virtue, a second family,
  or melee and ranged swapped. Reroll the shop for 2 gold, then 3, and so on.
- Excalibur starts every battle in the stone. The first hero, on either side, to defeat an enemy
  draws it: its holder deals x2 Fury, but every basic attack of the other side goes at the holder.
  Whoever defeats the holder takes the sword. The auto-battle pauses when a different move would change who gets it.
- Four heroes react to the sword: Arthur draws it when the fight starts, Bedivere never takes it
  (his kills send it back to the stone), Nimue's side takes 25% less damage on its holder, and
  Hengist deals +50% to an enemy holder.
- Overtime: from round 5, every hit deals 25% more each round (burn does not), so fights end and late swings happen.
- The boss, Morgana, charges Doom for a round in plain view, then fires it. Deal a quarter of her
  max HP in damage, or stun her, to break the charge. "Boss trial" starts a run at the boss.

## Changing and testing the design

Heroes, skills, synergies, and tuning numbers are data in `rules/src/data.rs`.

```sh
cargo test -p zoggers-rules                                    # the rules players rely on
cargo run -p zoggers-rules --example lab --release             # balance lab, about 4 minutes
cargo run -p zoggers-rules --example lab --release -- quick    # same questions, about 30 seconds
cargo run -p zoggers-rules --example lab --release -- runs     # only full runs and the shop
```

The lab plays battles and whole runs with bots that never give orders, that fire every skill as
soon as they can, and that plan ahead. It reports how much planning changes the win rate, which
rules create that difference, which heroes are too strong or too weak, and how hard a run is.

## Android

Needs the Android SDK, NDK, JDK 17+, and `cargo-ndk` (`.agents/setup` installs all of them).

```sh
rustup target add aarch64-linux-android
cargo ndk -t arm64-v8a -P 31 -o mobile/android/app/src/main/jniLibs build --release
cd mobile/android && ./gradlew assembleDebug
# APK: mobile/android/app/build/outputs/apk/debug/app-debug.apk
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

### Updates without reinstalling

At launch the app reads `version.json` from the latest GitHub release and offers to install a
newer build in place. Every build is signed with `app/zoggers-debug.keystore`, a debug key kept
in the repo on purpose so builds from any machine install over each other.

```sh
mobile/android/publish.sh "What changed"   # builds, then creates a GitHub release with the APK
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
