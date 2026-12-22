//! Integration tests for the compact agent-context artefact and build boundary.
//!
//! The build script writes the artefact under `OUT_DIR` and publishes its path
//! through `WEAVER_AGENT_CONTEXT_PATH`. The artefact tests read that real file
//! and compare it with an independent path fixture and the direct upstream
//! bridge result. Behavioural scenarios drive the same production builder and
//! checker with injected inputs, so no runtime API needs to export the module.
//!
//! The production modules are included by `#[path]`, exactly as the build
//! script includes them. Their test-only submodules live outside those files,
//! so this target gets the production code without duplicating the unit tests.
//!
//! File access goes through `cap_std` rather than `std::fs`, per the workspace
//! capability policy. Helpers return `Result`, so no helper needs `expect` or
//! `unwrap`.

#[path = "../src/command_ir/mod.rs"]
mod command_ir;
#[path = "../src/command_surface/mod.rs"]
mod command_surface;
#[path = "../src/command_surface/tree.rs"]
mod command_tree;
#[path = "../src/compact_metadata/production.rs"]
mod compact_metadata;

#[path = "compact_metadata/artefact.rs"]
mod artefact;
#[path = "compact_metadata/bindings.rs"]
mod bindings;
#[path = "compact_metadata/scenarios.rs"]
mod scenarios;
#[path = "compact_metadata/world.rs"]
mod world;
