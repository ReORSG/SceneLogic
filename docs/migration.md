# Migration

The target repository URL is the standalone repository's existing origin,
git@github.com:ReORSG/SceneLogic.git. Client and Tools should record the same
commit as a mode-160000 gitlink and initialize that recorded revision. Consumer
code should resolve the crate from its own submodule directory. Updating the
shared implementation requires making the new commit available first, then
moving both gitlinks to that revision and running their compatibility tests.

## Source layout

The public document types remain under `document`. The internal modules group image,
audio and text bindings, document assembly, interaction rules, frame generation
and edits. The Tools load-plan adapter is now in `rust/documents/load_plan.rs`.
The checks below record the paths and pins used at the time of each migration.

## Original integration state

Client and Tools use local `SceneLogic` path dependencies. The two working
trees have staged gitlinks at `043e8c8`; the registration is not in the
consumer commits yet. Both path dependencies build against that revision.

## Candidate revision check

The `be33eb0` migration was checked offline in temporary copies of Client
`6b8815a7`, Tools `aa77d9d` and Client's recorded GameLogic revision
`3187ae2`. The existing repositories and their staged gitlinks were not
modified for the check.

- In Client, remove the lifetime argument from `Ticket` in
  `src/ui/view/prepare.rs`. Borrow the ticket at `Plan::prepare` and
  `Plan::complete`, and borrow the request in `src/ui/runtime.rs` at
  `Controller::commit`.
- In Tools, borrow the ticket when calling `SceneDocument::load_plan` in
  `rust/load_plan.rs`.

With those changes, Client passed `cargo check --offline --locked --target
wasm32-unknown-unknown`. Tools passed the native `scene-tools-bridge` check and
the `scene-preview-clock` check for wasm32.

The temporary Client adapter then replaced its particle declaration and
texture validators with `document::embedded_particle_plists` and
`atlas::particle_texture`. Asset reads and errors still passed through the
Client resolver. Client's contract WASM and both Tools bridges built against
`be33eb0`. The Client animation, audio and Scene runtime suites passed all 84
tests, and the cross-consumer suite passed all 28 tests against those builds.
The ticket call-site changes were subsequently applied in the consumer
repositories when both working trees advanced to `043e8c8`. Browser/WebView
playback with existing assets and the remaining new API integrations still
need verification.

The first consumer comparison should use the same authored Scene, resource
metadata, input sequence, and timestamps. Compare normalized references,
draw order, matrices, UV and hit results, then compare load and activation
decisions before removing the old implementations. See
[specification differences](specification_differences.md) for compatibility
decisions that remain open.
