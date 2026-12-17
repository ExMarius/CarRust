# CarRust

CarRust is a Horizon 26.3 native-mod repository pinned to Launcher 0.2.109 / game build `f1bb66f`. Its root contains the current `horizon-mod.toml` native pin, Cargo crate, Rust sources, data, and already-generated assets so a source-based GitHub install does not need Python.

## Repository contents

- `horizon-mod.toml`: native `.hmod` manifest pinned to Horizon `f1bb66f353cf67f2aa4665293fc75c8d91186fc7` and Horizon Mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`.
- `Cargo.toml`: official SDK API dependency path (`.horizon/sdk/api/crates/horizon-mod-api`); the launcher/tool restores the matching SDK.
- `assets/`, `data/`: Creative tab, Elegy item, three generated OBJ/MTL models, `neoforge:obj` wrappers and compact material textures. Models and textures are committed, not built at install time.
- `src/runtime.rs`: std-only two-axle vehicle simulation, fixed six-part rig transforms, interpolation-ready quaternions, dirty tracking, surface grip, drift/boost, and distant-detail flag.
- `src/horizon_bridge.rs`: concrete f1bb66f host helpers for six `item_display` summons, per-display item assignment, quaternion transformations, 3-tick interpolation, dirty-gated transform updates, rollback after partial spawn, and entity removal. `src/lib.rs` exposes placement, tick, and teardown adapters around the pure runtime. These adapters are not yet subscribed to the interaction/tick hooks.
- `.github/workflows/check.yml`: validates generated content, restores/checks the exact-build SDK, runs tests and builds the source `.hmod` on pushes and pull requests.

The vehicle mesh is an original procedural **Elegy-RH8-inspired** design, not an extracted or exact Rockstar/GTA asset. The OBJ representation follows the JSON loader wrapper structure present in the reference content project; actual in-game rendering and item-display behavior still need a launcher/client test.

## Build / install from GitHub

In Horizon Launcher, use **Add a native mod from GitHub** with this repository or a commit URL. The root manifest pins the exact target build. The launcher must still fetch/build against its own signed SDK and may show its normal native-code trust prompt; GitHub Actions tests the package but cannot bypass launcher security consent.

On Windows with the pinned Rust toolchain and `cargo-horizon-mod` installed, run `build.bat`. Or run:

```text
cargo horizon-mod check
cargo test
cargo horizon-mod build
```

The generated package is `target/horizon-mod/carrust.hmod`. Asset regeneration is optional for installation because generated OBJ/MTL/PNG/JSON files are committed:

```text
python tools/generate_elegy.py
python tools/validate_assets.py
```

## Current gameplay limitation

The project now has the correct native source-package structure for GitHub-based builds, but is **not yet a playable car mod**. The registered Creative item is present; right-click vehicle spawn, six `item_display`s, driver input routing, server tick synchronization, and cleanup are not wired. I have left those seams explicit rather than substituting unverified behavior for the f1bb66f API.
