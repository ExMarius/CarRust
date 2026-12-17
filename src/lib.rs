pub mod horizon_bridge;
pub mod runtime;

#[derive(Default)]
struct CarRust;

// Native package entry point. Vehicle hooks are wired here only when their
// exact f1bb66f event/host contracts are implemented and SDK-checked.
#[mod_api::horizon_mod]
impl mod_api::Hooks for CarRust {}
