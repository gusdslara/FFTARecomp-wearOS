//! Native execution of recompiled GBA code, shared by every game shell.
//!
//! A [`Runner`] gets its code from one of two places:
//! - the device compiles the player's ROM with TinyCC ([`Runner::prepare`]), sealed in a cache;
//! - a computer compiled it ahead of time (`rcg-export` + the NDK's Clang), and the app carries
//!   the result as a shared library ([`compiler::load_precompiled`]). It is used only when it
//!   was made from the very ROM that is loaded and by this version of the recompiler.
//!
//! Addresses without native code are interpreted and, on devices, compiled in the background.
pub mod cache;
pub mod compiler;
pub mod profile;
mod runner;

pub use runner::{NoHooks, Hooks, Runner, MAX_STEPS};

/// Identifies the recompiler sources and target: objects from another version are never loaded.
pub const CACHE_TAG: &str = env!("RECOMP_CACHE_TAG");
/// Version of the contract between generated code and the runtime (RtApi and block layout).
/// Code compiled ahead of time for another version is refused.
pub const PRECOMPILED_ABI: u32 = 1;
