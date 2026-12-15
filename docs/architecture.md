# Architecture

SceneLogic is a platform-independent Rust library. It accepts typed Scene
data and returns deterministic validation results, placement, visibility,
input decisions, load plans, and editing results. The current public modules
are documented in [the API reference](api_reference.md).

## Repository boundary

Client and Tools are intended to pin the same revision of the standalone
SceneLogic repository via a Git submodule named SceneLogic. Each consumer
uses its own checked-out submodule as a path dependency. Neither consumer
has the submodule registered in the current checkout.

## Runtime flow

1. The adapter receives and decodes the Scene source.
2. The typed Scene definition is prepared into a verified asset layout,
   placement matrices, scroll membership, and initial visibility.
3. The caller asks for a resource plan and performs its reads and decoding.
   Discovered dependencies are reported to the plan with the transition ticket.
4. Rendering consumes geometry and drawing plans. The input state machine
   returns the accepted activation for the current Scene and layout.
5. The adapter evaluates game-specific conditions and executes gameplay
   actions. The core resolves declared destinations and rejects stale tickets.

Filesystem operations, browser APIs, GPU submission, audio devices, font
rasterization, and network and storage operations belong in adapters. The
core also does not own game-only action implementations. See
[implementation status](implementation_status.md) for pending integration and
format support.
