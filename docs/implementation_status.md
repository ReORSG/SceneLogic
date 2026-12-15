# SceneLogic implementation status

| Scope | Current status |
|---|---|
| S01 | Scene v2 wire envelopes can be parsed and serialized with duplicate-key rejection and the Client input size limit. A typed preparation entry point connects layout, asset kinds, transforms, labels, scroll membership and visibility. Conversion from wire asset payloads to preparation inputs and remaining appearance fields are pending. |
| S02 | Typed SceneID, sorted index construction and verification, index JSON, and qualified asset references are implemented. SHA-256 adapter wiring and cross-consumer naming parity remain pending. |
| S03 | Typed and wire Scene definitions share the layout that flattens nested show definitions, validates references and flags, and merges absolute child layers with root order. Consumer integration remains pending. |
| S04 | Logical paths, filename-only ASCII folding, direct images, plist sprite sources, and shared font path checks are implemented. Wire decoding covers primary image, button and toggle sources, including UV and explicit atlas storage. Prepared Scene dependencies include typed image states, audio, animation and font references. Remaining nested appearance fields and consumer parity are pending. |
| S05 | The independent crate implements the Scene dimensions, affine placement and inverse, and safe-area viewport. Consumer integration and the remaining geometry operations are pending. |
| S06 | Shared validated UV and pixel rectangles, nearest-even edge restoration, authored decimal UV, and background cover are implemented. Normal image sizing differs between Client and Tools and needs consumer fixture comparison. |
| S07 | Variable-width button geometry and draw-only press transform are implemented. Scene JSON decoding validates both states, including repeated parts, edge modes and press-scale settings, and connects resolved parts to geometry. Consumer wiring and pixel parity remain pending. |
| S08 | Scene JSON decoding connects nine- and three-slice modes, image and UV, and placement to shared patch generation and bounds. Consumer integration and shared output limit selection are pending. |
| S09 | Per-placement drawing quads, scissor, shared viewport projection, and hit testing are implemented. Scene layering, overlap policy, and consumer parity are pending. |
| S10–S11 | Typed exclusive toggle proposals and visibility closure are implemented, including shared targets, structural hide, and group overrides. Scene JSON can build the graph from a validated layout, toggle events and scroll membership. Consumer integration and parity remain pending. |
| S12 | Scroll commands validate and apply atomically. Group membership, unique hit selection, wheel displacement, and content clamping are implemented. Target selection and clamp policy still need consumer fixture comparison. |
| S13 | Typed pointer capture, cancellation, and one-time release are implemented. Unique runtime and frontmost editor selection are available. Consumer wiring and action-intent dispatch are pending. |
| S14 | Scene names, route validation and resolution, reference diagnostics, and transition tickets are implemented. Scene document traversal, resource readiness integration, and action dispatch remain pending. |
| S15 | Typed asset bindings produce a ticket-scoped load plan with deduplicated resources, priority propagation through discovered dependencies, and critical readiness. Prepared Scenes now feed the load planner; raw JSON traversal and real loaders remain pending. |
| S16 | Atlas frame restoration plans validate packed and original bounds, trim, rotation and UV applied in restored coordinates. Binary plist parsing preserves shared objects and validates scalar and container bounds. Binary plist values now feed frame enumeration and both packed and logical rectangle layouts. XML conversion, texture metadata integration and consumer wiring are pending. |
| S18 | Armature frame selection, easing, keyframe interpolation, and ordered bone poses are implemented. Widget sampling and poses now include sparse keys, anchors, inherited opacity and loading bars. Scene-level animation clocks, ExportJson integration and consumer wiring remain pending. |
| S19 | Label and font-reference validation, measured raster bounds, and parent-relative placement are implemented. Font engine selection, font publication, and consumer integration remain open. |
| S20 | BGM selection, generation checks, permission waits, and the shared effect reservation limit are implemented. Scene audio registry parsing, transition policy parity, and consumer playback wiring remain pending. |
| S21 | Isometric projection, inverse, range checks, editor-compatible rounding, and saved position diagnostics are implemented. Editor wiring and comparison with existing scenes remain pending. |
| S22 | Typed rename and deletion preserve asset references and regenerate embedded layers. Copy, conversion, group edits, and document integration remain pending. |
| S23 | Typed v1 header upgrade and exact legacy generated-PNG candidate selection are implemented. JSON traversal, byte hashing, rewrite and Tools integration remain pending. |
| S24 | Root Action bindings and external identifiers resolve through a typed control index, with scope, ambiguity and transition checks. Prepared Scenes now expose the control index. Quest file parsing and consumer wiring remain pending. |
| S25 | Client-compatible fingerprint framing, derived resource key framing, and material revision comparison are implemented. Canonical Scene inputs, hashing adapters and consumer integration remain pending. |
| S17 | ExportJson structure classification, scoped dependency lookup, default atlas naming, and motion and sprite indexes are implemented. Raw ExportJson loading, model normalization, and adapter comparison remain pending. |

The Client and Tools submodules, consumer parity tests, and consumer setup documentation are pending. This repository has an [architecture overview](architecture.md), [Scene contract](scene_contract.md), [API reference](api_reference.md), [migration record](migration.md) and [test report](test_report.md).

Native tests (53), Clippy and the wasm32-unknown-unknown compile check pass. Local submodule cloning for both consumers failed Git's ownership check. Neither consumer is linked to this crate yet.
