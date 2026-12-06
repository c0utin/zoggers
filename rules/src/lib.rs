//! Zoggers rules: a tactical take on the 2013 "social card battler".
//!
//! Pure Rust with no engine dependency, so the app, the tests, and the balance lab
//! (`cargo run -p zoggers-rules --example lab --release`) all run the same rules.
//!
//! - [`data`]: heroes, skills, synergies, and tuning numbers.
//! - [`battle`]: one fight.
//! - [`run`]: draft, map, rewards.
//! - [`ai`]: enemy planning and simulated players.
//! - [`moments`]: the auto-battle's pauses, where the player makes the decisions that matter.

pub mod ai;
pub mod battle;
pub mod data;
pub mod moments;
pub mod relics;
pub mod rng;
pub mod run;
