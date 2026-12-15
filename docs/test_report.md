# Test report

## Shared crate

The native suite currently runs 50 tests covering projection and clipping,
UV round trips, slices, button states, visibility and input, load planning,
transition tickets, atlas restoration, motion and Widget poses, text bounds,
audio generations, edit and migration operations, fingerprints, and Scene
preparation.

Verification commands run from the SceneLogic repository:

```text
cargo fmt --check
cargo test --offline --locked
cargo clippy --offline --locked --all-targets -- -D warnings
cargo check --offline --locked --target wasm32-unknown-unknown
cargo build --offline --locked --target wasm32-unknown-unknown
```

## Consumer verification

These are shared-crate checks. There is no Client/Tools parity result for
the new crate yet. The submodule integration blocker prevents verifying the
actual consumer entry points, formats, and native/WASM adapter results.
