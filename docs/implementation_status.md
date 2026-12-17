# SceneLogic implementation status

Tools calculates camera pan, zoom and marquee overlay geometry in Rust/WASM
(`6793d5c`, S05/S22). Pan uses the shared Scene dimensions and existing
CSS-to-logical conversion; zoom retains button and wheel factors. Marquee
drawing and selection use the same normalized bounds, including reverse
drags and edge contact. All 58 Scene editor adapter tests, WASM build and
Clippy passed. Live WebView gestures remain unverified.

Tools plans native animation sheet pages and shares tile coordinates with
preview WASM (`f40d5ed`, S18). Python requests the complete page plan once
per sheet and performs image compositing and PNG encoding. The existing
pixel budget now includes padding in the final row; the cache format was
advanced for the changed packing. Native page plans and WASM crops agree
on full-resolution tiles and bounded multi-page batches. All 57 Scene
editor adapter tests, native and WASM builds and Clippy passed. Python
compositing and live WebView playback remain unverified because the
Python executable could not be accessed in this environment.

Tools calculates per-placement animation frames and sheet crop rectangles
in Rust/WASM (`e605d2b`, S18). Placement elapsed ticks use the shared clip
frame evaluator; the selected sheet page uses checked integer tile
coordinates. The browser retains decoded image handles and first-frame
readiness events. The existing regression covers independent placements,
loop and hold boundaries, multiple pages and invalid crop geometry.
All 56 Scene editor adapter tests, WASM build and Clippy passed. Live
WebView playback remains unverified.

Tools builds the editor layer tree in Rust/WASM (`0964597`, S09/S22).
The adapter uses shared draft visibility membership, including first-group
ownership of duplicate draft memberships. Group containers appear at their
first member's position, with empty groups appended in authored order.
The editor retains live asset records and caches the plan by structural
input. All 56 Scene editor adapter tests, WASM build and Clippy passed.
Live WebView layer interaction remains unverified.

Tools validates numeric transform input, adjusts scale fields by wheel,
converts rotation units and calculates new asset placement in Rust/WASM
(`a7871b3`, S05/S22). The existing editor bounds, grid rounding and
rotation operation order are preserved, using the shared Scene dimensions.
All 55 Scene editor adapter tests, WASM build and Clippy passed. Live
WebView form interaction remains unverified.

Tools calculates scroll viewport editor handles, border hits and drag
positions in Rust/WASM (`34eb2f0`, S09/S22). Handle placement uses the
shared affine camera and rectangle hit contract; the host supplies measured
label width and owns pointer capture. The existing grid rounding, drag
threshold and coordinate bounds are applied in Rust. All 54 Scene editor
adapter tests, WASM build and Clippy passed. Live WebView interaction
remains unverified.

Tools applies UV field wheel adjustments in Rust/WASM (`b0176a2`,
S06/S22). Pixel origins, extents and normalized edges share the pointer
editing crop calculation and shared PixelRect validation. The regression
covers all eight fields, one-pixel extents, image boundaries, invalid input
and independent pointer drag state. All 53 Scene editor adapter tests,
WASM build and Clippy passed. Live WebView wheel interaction is unverified.

Tools calculates rotation and scale handle geometry and selection in
Rust/WASM (`df3530f`, S05/S22). Drawing and pointer selection use shared
affine-projected corners, the same outward rotation handle, and the same
zoom-adjusted hit radius. All 53 Scene editor adapter tests passed,
including rotated and reflected geometry, hit boundaries and overlapping
handles. WASM build and Clippy passed. Live WebView interaction remains
unverified.

Tools calculates keyboard selection movement in Rust/WASM (`d2d8da7`,
S05/S22). The adapter uses the shared isometric projection for typed
coordinates and nudges, applies a uniform displacement based on the first
snapped selection, and rejects the entire batch when a position exceeds
the editor bounds or cannot preserve the displacement. Keyboard events,
focus and undo coalescing remain in the host. All 52 Scene editor adapter
tests, WASM build and Clippy passed. Live WebView keyboard interaction
remains unverified.

Tools resolves root and embedded visual registry references in Rust/WASM
(`8dc8342`, S03). The adapter applies shared draft ordering and canonical
asset reference construction, preserves invalid draft names for repair,
and traverses nested show events using shared document logic. The editor
uses returned indices to retain live record identity. All 51 Scene editor
adapter tests and 66 consumer parity tests passed. Both WASM builds and
Tools WASM Clippy passed. Live WebView editing remains unverified.

Tools assembles button appearance edits in Rust/WASM (`ac11d80`, S07/S22).
The adapter preserves the authored record, replaces the selected image
fields, constructs repeated and separate-edge states, and copies the idle
image fields for press-scale buttons. The shared appearance parser validates
both assembled states. Odd-width explicit edge splitting also runs in Rust.
All 45 Scene editor adapter tests and two shared button tests passed,
including preserved press-scale precision, invalid inputs and conversion
back to single images. WASM build and Clippy passed. Live WebView editing
remains unverified.

Tools calculates UV handles and crop gestures in Rust/WASM (`ec9006e`,
S06/S22). The shared affine projection maps the handles and the pointer;
drag updates preserve the initial rectangle and validate the resulting
positive, bounded pixel extent through `PixelRect`. Browser capture and
gesture cancellation remain in the editor. All 44 Scene editor adapter
tests and three shared UV tests passed, including reverse drawing, edge
clamping, resizing, authored UV conversion and ending a drag. WASM build
and Clippy passed. Live WebView drag interaction remains unverified.

Tools calculates slice editor mode changes and guide interaction in
Rust/WASM (`57ddb9e`, S08/S22). Both editor entry points use the same
active-edge normalization. Guide selection measures CSS-pixel distance,
and dragging clamps each edge to leave the center in the source, base and
scaled output. The existing editor regression covers mode switches, ties,
inactive guides, hit tolerance and constrained drags. All 43 Scene editor
adapter tests, the WASM build and WASM Clippy passed. Live WebView guide
interaction remains unverified.

Tools calculates new-window dimensions, default borders and editor geometry
validation in Rust/WASM (`117e0bf`, S08/S22). The adapter preserves the
existing 1.5-scale placement and one-fifth border policy, delegates valid
geometry to the shared Window contract, and returns diagnostic codes for
the editor's messages. All 43 Scene editor adapter tests and three shared
window tests passed, including invalid modes, source and output centers,
nearest-even defaults and raster limits. WASM build and Clippy passed.

Tools calculates marquee selection and grouped drag translation in Rust/WASM
(`792f04a`, S05/S22). The selection batch consumes shared affine placements
and transformed content bounds, includes edge contact, and preserves indices
when another draft entry is invalid. The same translation adapter calculates
preview and commit positions for all selected elements. All 66 consumer
parity tests passed, including reflected bounds, degenerate selections and
uniform translation. Native and WASM builds, WASM Clippy and syntax checks
passed. Live WebView gestures remain unverified.

Tools calculates editor drag snapping in Rust/WASM (`ca863dc`, S05/S22).
Grid rounding, nearest edge and center alignment, adjacent-center midpoint
selection, zoom-dependent tolerance and guide positions retain the existing
editor policy. The host supplies loaded source extents and visible peer
positions. The consumer comparison covers negative grid ties, alignment,
equal spacing, zoom tolerance and invalid input. All 66 parity tests,
native and WASM builds, WASM Clippy and syntax checks passed. Live WebView
drag interaction remains unverified.

Tools calculates editor rotation and scale gestures in Rust/WASM
(`ddaa4c9`, S05/S22). It unprojects the pointer through the shared affine
placement to obtain rotation-local displacement, preserves the existing
angle snapping, aspect-ratio option, rounding and scale limits, and returns
the edited values to the editor. The consumer comparison covers rotated
axes, uniform scale, limits, angular wrap, snapping and invalid inputs.
All 66 parity tests passed. Native and WASM builds, WASM Clippy and syntax
checks passed. Live WebView drag interaction remains unverified.

Tools validates new existing-asset and scroll-group events through shared
visibility and command rules (`5a2c96b`, S11/S12/S22). The native adapter
projects the edited owner, root references and scroll membership, so a
candidate is checked together with that owner's existing reference events.
All 66 consumer parity tests passed, including duplicate targets, self
references, missing groups, group membership collisions and the permitted
self-hide case. Native and WASM builds, native Clippy and syntax checks
passed. Live WebView event editing remains unverified.

Tools plans embedded show-image creation in Rust (`006fe4e`, S03/S22).
The adapter validates the shared image-source contract, allocates an unused
canonical name, and derives the absolute layer from the draft visual count.
Event commits preserve surviving visual order, append new children, and
use the shared deletion transaction to clean up removed descendants.
All 65 consumer parity tests passed, including name collisions, invalid
sources and layer compaction. Native and WASM builds, native Clippy and
syntax checks passed. Live WebView event editing remains unverified.

Tools validates the complete authored transition with the shared
`TransitionBinding` parser via WASM (`8820ffa`, S14). The adapter reports
the failing conditional row, including duplicate and invalid condition
names and invalid destinations. The editor retains its local Windows
filename restriction. The separate condition-list validator was removed.
All 64 consumer parity tests passed, including invalid route counts and
diagnostic reset. Native and WASM builds, WASM Clippy and syntax checks
passed. Live WebView form interaction remains unverified.

Tools routes root critical and prefetch edits through a native transaction
(`e2bde07`, S15/S22). The visual inspector and audio registration adapter
reuse the same flag update and shared layout validation, preserving the
other flag and registration order. The consumer tests cover independent
flag changes and refusal of missing or embedded targets. All 64 consumer
parity tests passed. Native and WASM builds, native Clippy and syntax checks
passed. Live WebView interaction is unverified.

Tools applies inspector initial-toggle changes through the shared grouping
transaction (`8d8ff9e`, S11/S22). The native adapter handles independent
defaults and rejects turning off the only selected exclusive member. The
editor applies validated field patches only while the originating inspector
and document remain current. All six editor grouping tests passed with
rebuilt native and WASM bridges. Native Clippy and syntax checks passed.

Tools applies audio registration changes through a Rust transaction
(`b35ae3c`, S20/S22). New sounds use shared root insertion and loading flags;
renames use the shared document reference rewrite. Replacements retain the
authoring path and format policy, and the editor preserves registry order.
All 64 consumer parity tests passed, including insert, rename, replacement,
loading flag changes, and invalid input. Native and WASM builds, native
Clippy and syntax checks passed. Live WebView interaction is unverified.

Tools creates an exclusive toggle row through shared root insertion and
toggle grouping (`dfb6735`, S22). The native adapter calculates positions
using the existing editor spacing and rounding policy, validates the layout
and group, and returns the entire creation plan before a single editor edit.
All 27 document tests and 63 consumer parity tests passed, including edge
clamping, initial selection and embedded name collision. Native and WASM
builds, native Clippy and syntax checks passed. Live WebView creation has
not been exercised.

Tools creates root visual registrations through `SceneDocument::insert_root`
(`5d2dce7`, S22). The native adapter returns the validated record and layer
order. The editor checks that the draft and form are still current before
applying a single edit. The shared insertion regression and all 62 consumer
parity tests passed, including collision with an embedded asset. Native and
WASM builds, native Clippy and syntax checks passed. Live WebView creation
has not been exercised.

Tools cancels pending preview BGM by its shared audio ticket (`7764527`,
S20). The WebView passes the request's ticket to Rust, preserving the active
track and rejecting cancellation of a superseded ticket. All four shared
audio tests and 61 consumer parity tests passed. The native Tools bridge,
both WASM consumers, Tools WASM Clippy and formatting checks passed.

Client consumes the shared `FileReadOrder` through its WASM Scene queue
(`b73e9a55`, S15, pin `9c8ecdc`). Concurrent reads use canonical relative
paths, declared priorities and required binding ranks. Scene disposal also
releases the main and temporary toggle queues. All 156 related Client tests,
the WASM build, Clippy and formatting checks passed.

Independent Client sprite states and repeat parts become runnable together
(`3dde8a9b`, S15), so the file queue can apply declared priority within a
single binding. Geometry and diagnostics consume results in authored order;
failed or cancelled loads release images completed before or after failure.
`FileReadOrder` owns its plan data for reuse across browser read batches
(`805e9ea`), pending adoption when the consumer pin includes it. The 71
Client Scene runtime tests and four shared loading tests passed.

Client includes attached sound effects in each owner's Scene entry, prefetch
and newly visible critical toggle dependency closure (`b9357e95`, S15).
The shared load plan propagates priority, and each effect has its own
readiness record and retryable audio preparation. Title preflight includes
the critical effects. SceneLogic also exposes `FileReadOrder` for concurrently
runnable reads, including dictionary alias ranks and discovered required
dependencies (`d8b0364`). The browser queue can adopt that API when its
submodule reference includes it. Six Client Scene View tests, 70 Client
Scene runtime tests and four shared loading tests passed.

Client builds its ordered runtime Scene frame through one Rust request
(`3f238267`, S09). The request joins available sprite states and evaluated
animation parts to the shared Scene layout, button visual and scroll
placement functions. The WebGL draw plan includes validated tint and blend
metadata (`bbed300f`). The browser retains image handles and submits the
resolved plans. Nine native Scene/render tests, 154 browser-adapter tests
and three rebuilt Client/Tools WASM comparisons passed. The comparisons
use the new frame request for translated sprites and clipped pointer hits.

Client and Tools pin `aaf1808` and consume SceneLogic's strict and legacy
keyframe ordering (`5ad2038a`, `9ea6a85`, S17). Tools also delegates its
preview parent-first hierarchy to the shared skeleton resolver and returns
draws in authored bone order (`d2ffcbc`). The existing comparison covers
out-of-order frames, parent definitions following children, cycles and
particle draws. All 13 Client animation tests and five consumer comparisons
passed. The 15 Pillow-dependent Tools tests were skipped.

SceneLogic exposes stable authored key indices for strict runtime and legacy
viewer timelines (`e8ec676`, S17). Its strict ExportJson movement decoder
uses those indices. Tools moves preview timeline sorting and source duration
normalization into its native Rust bridge (`f53e81b`). Both consumers use
shared blend-factor validation (`0ca28cae`, `ed2fb8f`), retaining explicit
zero and rejecting invalid destination factors. Client prepares its hierarchy
from the validated value directly (`8380b433`). Both consumers currently pin
`76ea70a`; their ordering adapters can adopt the new shared API when available.
The 21 shared tests, 13 Client animation tests, four consumer comparisons and
one Tools movement layout test passed. Clippy passed for all three crates.
The 15 Pillow-dependent Tools tests were skipped.

Client resource preflight and runtime use the same raw structure input
framing and dependency validation (`549bc2f4`, S25). Prepared Quest movement
reuse checks both structure digests and the selected Armature (`9ef65149`).
Tools serializes structured pose cache parameters through SceneLogic
(`44d8ed8`), preserving the existing cache preimage. Canonical Scene identity
requires the authored scroll registry order so overlapping input priority
affects the identity (`baf0390`). The 154 Client tests, four shared fingerprint
tests and three consumer fingerprint comparisons passed. The two Tools
Pillow-dependent disk cache tests were skipped because Pillow is unavailable.

Client delegates authored Armature frame positions and cycle completion
directly to the shared `Timeline::sample_at`, `pose_at`, and `sample_frame`
APIs (`705201d6`, S18). The JSON adapter selects the relevant key segment
without converting it into a synthetic integer-frame interval. All 13
Client animation tests and 60 rebuilt consumer comparison tests passed.

Both consumers pin `5f1bc49` and use the common scroll selection, wheel
normalization and content clamp (`a6a2e2e4`, `5a9cea0`, S12). Client preserves
the authored registry order through validation and measures loaded sprite
and current animation geometry. The three shared scroll tests, four Client
render tests and two rebuilt consumer WASM scroll comparisons passed.

Both consumers pin `ae30139`. Tools evaluates editable visibility through
SceneLogic (`a601fdb`, S10/S11). Client and Tools validate window geometry
without an additional scaled-output ceiling, while Tools enforces its
raster allocation limits during preview (`526e05ab`, `e301b55`, S08).
All 22 Client Scene tests, 57 Tools editor tests and 60 consumer parity
tests passed, including the maximum-scale window geometry.

Both consumers pin `087787e`. Tools delegates valid and invalid draft
visual layer ordering to the shared document API (`94693f0`, S03).
The shared implementation preserves first-claim layer placement and
unplaced draft entries. All 29 shared document/layout tests and 56 Tools
editor tests passed. Shared Clippy and format checks passed.

Client ordinary image geometry now restores UVs through the same pixel
rectangle conversion as Tools (a75ee071, S06). Both consumers use the
restored pixel extent for hit tests. All 60 cross-consumer parity tests
and 11 Client geometry/render tests passed.

Both consumers now pin `8a83a18`. Tools uses the shared draft root ordering,
canonical raster-key serialization, and scroll placement. Client now uses
the same `ScrollViewport::place` API for scroll translation and clipping
(`7fc8ddcc`, S09/S12). All 15 Client Scene view and runtime tests passed.
The consumer parity test also passed with freshly built Client and Tools
WASM, covering both-axis scroll placement and hit boundaries.
The Client atlas adapter and the Tools runtime inspection command expose shared runtime
texture tiers. Client dependency search uses the shared asset-root scope
directly. Tools applies file checks and discovered dependencies to the
shared initial readiness plan. Preview can remain open while the status
reports a blocked game start. File I/O and image decoding stay in the host.

At `2056ddc`, Client and Tools started ordinary
button-opened scroll groups closed and use the shared visibility graph to
open them. Tools Canvas and Pillow adapters select linear scaling for Scene
slices. The release Client WASM build, 323 Client and comparison tests,
and 53 Tools tests passed. Real browser pixels and Pillow output remain
unverified, with Pillow unavailable to the Python launcher used here.

Both consumers pin `e3e3c54`. Client uses the shared pending-file and
binding pairs in entry and toggle diagnostics. A blocked toggle retains
its old state and invalidates the incomplete model so that the next
attempt reloads it. The Client release WASM build, 323 Client and
comparison tests, and 53 Tools tests passed with this pin.

Client readiness now retains the discovered paths even when the decoded
model reports completion. The runtime regression checks that an unfinished
pressed image blocks the transition and that prepared images are disposed.
All 124 Scene runtime and consumer comparison tests passed.

Both consumers pin `84451ec`. Tools `74ccb73` uses the shared typed button
parts in diagnostics. The repeated-button comparison checks that Client
preflight and Tools diagnostics identify the same source files, including
the separate atlas cap, its sprite name, and its explicit storage mode.
The release Client WASM build and all 323 Client and comparison tests passed.

Both consumers pin `63606f6`. Client uses the shared button source iterator
for title preflight and runtime image loading. The runtime test verifies
the edge, repeat, and separate right edge read order for both states.
The Client release WASM build, 323 Client and comparison tests, and 53
Tools tests passed on this pin.

Both consumers pin `3cf4a14`. Client `3935854e` uses the shared plan to
identify bindings blocked by required files. The regression in `3c2e6da0`
checks that a prepared binding still reports its missing resource when a
discovered file is unfinished. The Client release WASM build, 323 Client
and comparison tests, and 53 Tools tests passed.

Tools `01ba4e8` resolves attached preview effects with the same SceneLogic
function as Client. The WASM test covers absent, exact, mismatched case,
and malformed references. All 52 Tools tests and 56 comparison tests
passed, along with WASM Clippy and formatting.

Client `8654b579` uses the shared attached-effect resolver in the runtime.
The WASM regression in `8e39ff39` checks a prepared Scene with and without
a registered effect. All 133 Scene runtime, audio, and consumer comparison
tests passed after the release WASM rebuild.

Tools `c506301` uses the shared Canvas projection for attached text, and
`85beba1` draws its raster using the same bounds as selection and hit
testing. The 107 Tools and comparison tests, WASM Clippy, and formatting
passed after rebuilding the preview WASM.

Both consumers pin `19be60c`, which projects Canvas sprites and WebGL
quads with the same surface transform. The rotated and reflected fixture
compares Tools' actual Canvas raster matrix with Client's WebGL vertices.
The Client release WASM build, 322 Client and comparison tests, and 52
Tools tests passed on this pin.

`Placement::draw_on_surface` exposes the draw transform and clip in CSS
coordinates for Canvas adapters. It shares visibility, invertibility, and
clip checks with WebGL quad planning. The 29 drawing and document tests
passed, including the comparison between the Canvas projection and the
WebGL plan. Both consumers pin `c3a20ab`, and Tools `cbb3112` uses the
shared Canvas transform for sprite drawing. Its 52 tests and the 55
consumer comparisons passed. The Canvas group clip is still applied
separately around the sprite and its attached labels.

`SceneLayout::draw_order` includes `background.main` before the validated
visual layers and is used by the prepared frame. Client `d9c4a0c9` and the
Tools saved Scene preview in `7b60e72` use the same iterator at pin
`7cf536f`. The 52 Tools tests and 55 consumer comparisons passed. The
comparison covers a background followed by nested layers through both
adapters. Tools editable drafts still use the draft layer path.

Client `55d71f23` uses shared viewport validation before reading draw
patches. Tools `f07b3c0` skips Canvas drawing when the shared viewport
returns no scroll clip. Its preview regression verifies that a wholly
offscreen group produces no clip or sprite transform. The 123 Client
runtime and comparison tests and the 107 Tools and comparison tests
passed in their respective runs.

Both consumers now pin `f507b91`. Client `5bcb0bcc` uses `Surface::from_css`
for the WebGL backing buffer. The drawing tests cover fractional device
ratios, collapsed axes, and invalid or overflowing dimensions. The Client
release WASM build, WASM Clippy, 322 Client and consumer tests, and 52
Tools tests passed with the updated pin.

Tools `1fdc80e` uses the same preview viewport for drawing and input. The
consumer comparison now verifies the visible width, pointer boundary, and
empty clip for scroll groups that extend beyond the canvas. All 55
consumer comparisons passed.

Tools `7bd6eb2` uses one conversion between editor translation and the
shared scroll offset for drawing, pointer hit testing, and wheel updates.
The Tools and consumer suites passed all 107 tests together, including
coalesced pointer clipping and wheel clamping. The preview WASM build,
Clippy, and formatting checks passed.

Tools `5435ad4` projects the editor's sprite outlines with shared Rust
rectangles and affine transforms. The consumer suite compares that export
with Client's draw vertices for the rotated and reflected fixture. All 52
Tools tests and 55 consumer comparisons passed, along with WASM Clippy
and formatting.

Shared viewport clipping now rejects zero-area and non-finite viewports
before generating draw plans or accepting hits. The native regression
covers clipped and unclipped placements. Native tests, the WASM compile
check, Clippy, and formatting passed. Consumer pins remain at `d5eab5b`.

Client `873cc97a` filters hidden layers during Rust draw planning, before
parsing their geometry. Layered sprites retain the parent visibility and
the original batch order. The WebGL adapter regression covers a hidden
parent with a visible child. The release WASM build, all 322 Client and
consumer Node tests, WASM Clippy, and formatting passed.

Client `a490996c` passes separate drawing and input transforms to the
shared `Placement` when generating WebGL batches. The adapter regression
checks that the submitted vertices use the draw transform while pointer
hits use the original transform. The release WASM build, WASM Clippy,
formatting, and all 322 Client and consumer Node tests passed.

The consumer suite now compares Client draw vertices with Tools projected
corners for a reflected, quarter-turn sprite with unequal axis scales. It
also checks Client scissor coordinates and both hit adapters at points
inside and outside the scroll clip. All 55 consumer tests passed. This
comparison exercises geometry through the WASM adapters.

The prepared frame now checks a captured control's full pointer path
against its input bounds and scroll clip. The document regression covers
overlapping layers, a path that exits the clip, disabled controls, and
empty paths. The native suite, all-target Clippy, and formatting passed.
Client continues to call the lower-level shared hit primitive at its
current pin. Prepared-frame integration remains open.

Tools already contains `codex_tools_particle_integration`. The Client
branch's pointer-path change is present in `7683b767`, and the Gravity
particle comparison is present in the shared suite. The focused Client
runtime and cross-consumer run passed all 122 tests.

Client `e840dc9a` connects the ticket-scoped dependency discovery and
finish methods to entry and toggle readiness. Browser reports now
distinguish discovered paths, completed files and prepared bindings.
The checks reject a partially ready report even if its binding reports
completion. Client still performs discovery while reading or decoding
source files. Four Scene view Rust tests, the release WASM build, WASM
Clippy and 321 Node tests passed.

Both consumers now commit SceneLogic `d5eab5b`. Client `33e19936` uses
the shared dictionary declarations, extension list and filename keys
in startup and compatibility checks. Tools `239d5eb` applies pasted
event references already filtered by SceneLogic. Client passed 20
asset policy tests, the release WASM build and 321 Node tests including
consumer comparisons. Tools passed 52 Node tests, Clippy and formatting.

Client `384a47d1` validates the full QuestID u32 range at the Scene
binding boundary. The active catalogue still requires every ID to
resolve to a verified Quest file. Comparison coverage exercises zero
with and without a known Quest and a value larger than u32. The release
WASM build and 321 combined Node tests passed.

Tools `1f8af24` reports a typed scroll edit failure if the original
Scene graph is valid. This keeps the draft repair fallback available for
already invalid graphs while preventing a second membership for a
valid Scene asset. Native build, Clippy, formatting, 52 Tools Node tests
and 54 consumer comparisons passed.

Tools `f9c2411` removes the extra background SE rewrite from the typed
edit bridge. The editor test runs the real native rename and delete
commands and verifies background and embedded button references.
All 52 Tools Node tests, Clippy and formatting passed.

SceneLogic filters copied event targets against the resulting visual
layout when pasting. The document test verifies that a source-only
reference is removed while existing destination references and remapped
copied references survive. Duplicate retains its existing event behavior.
The 26 document tests, Clippy and formatting passed. Tools now uses the
references returned by SceneLogic.

Tools `0a4561d` applies SceneLogic's paste membership without reordering
the authored scroll groups. Duplicate and paste now apply members through
the same adapter. The editor regression verifies nonalphabetical group
order, membership and a single Undo step. All 52 Tools Node tests passed.

Tools `d75e7a0` applies the duplicated asset, layer order and scroll
membership returned by the shared edit transaction. The editor preserves
the existing scroll-group registration order when applying the members.
The native build, Clippy, formatting and 52 Tools Node tests passed.

Client `f8c44754` verifies embedded atlas gzip during Scene inspection
using the same Rust decompression routine used by rendering and particle
validation. Inspection checks compression integrity without retaining an
inflated image. The release WASM build, WASM Clippy and all 321 Client
and consumer comparison Node tests passed.

Client `9a72ed21` enforces the external particle PNG/JPG requirement
during both startup inspection and rendering preparation. The
regression checks both paths against a GIF reference. The release WASM
build, WASM Clippy, formatting of the changed file and all 321 Client
and consumer comparison Node tests passed.

Tools `01a5350` resolves Scene particle texture references from the
logical plist path using shared runtime path validation. The native
bridge test compares the resulting path with Client and checks that
unsupported Scene image extensions remain available to the standalone
authoring bridge. Build, Clippy, formatting, 52 Tools Node tests and
54 consumer comparisons passed. Python integration remains unrun.

Tools `9ccbf99` computes the required atlas texture extent from shared
frame geometry and compares it with the image dimensions during Scene
diagnostics. The bridge comparison verifies the same packed extent as
Client. Native build, Clippy, formatting, 52 Tools Node tests and 54
consumer comparisons passed. The Python/Pillow regression for embedded
and external images was added and remains unrun in this environment.

Tools `d506ee7` filters external atlas candidates in strict Scene
diagnostics using the shared runtime dictionary format policy. Invalid
texture metadata is rejected as in Client. Tools' standalone viewer
still resolves its authoring formats. The native build, Clippy,
formatting, 52 Tools Node tests and 54 consumer comparisons passed.

Tools `45dd273` consumes the shared atlas page names for strict Scene
diagnostics. The comparison fixture distinguishes a texture page
from an ordinary sprite whose name ends in PNG. Native build, Clippy,
formatting, 52 Tools Node tests and 54 consumer comparisons passed.
Python warning rendering remains unverified.

Tools `54ba1e1` retains explicit atlas texture storage requirements
per Scene binding. The diagnostic adapter compares them with the storage
detected from the plist and reports the affected references. The native
build, Clippy, formatting, 52 Tools Node tests and 54 consumer
comparisons passed. Python warning rendering remains unverified.

Tools `0a16b11` retains requested sprite names and referring Scene assets
in the file-level diagnostic plan. The shared atlas parser provides the
actual frame names, and the Python adapter compares them after checking
the plist and its texture. The native bridge regression covers two
different sprite names sharing one plist. Native build, Clippy,
formatting, 52 Tools Node tests and 54 consumer comparisons passed.
The Python warning display remains unverified here.

Client `d8e3748a` checks a named sprite against the shared atlas frame
plan during both startup inspection and runtime loading, before opening
the texture. The regression verifies that a missing frame reports the
plist path through both entry points. All 321 Client and consumer
parity Node tests passed.

Tools `8b690fc` uses the shared embedded texture precedence for strict
Scene atlas diagnostics. Both Client and Tools now reject an invalid
higher-priority field even when a later texture is valid. Tools'
permissive atlas viewer still shows the fallback for inspection.
The native build, Clippy, formatting, 52 Tools Node tests and 54
consumer parity tests passed.

SceneLogic exposes the runtime dictionary extension list and filename
key calculation separately from Scene path validation. This allows a
consumer to normalize a validated manifest path without applying Scene
root restrictions. The asset tests verify directory case preservation
and ASCII-only folding of the filename. Client uses these helpers for
startup and dictionary compatibility checks.

Tools `066d068` reads scroll endpoints directly from SceneLogic's
offset limits. The parity suite now verifies clip edges, wheel
movement and limits through production exports. The WASM build,
Clippy, formatting and 54 comparison tests passed.

Tools `b88df45` stops an effects player and releases its shared reservation
if the authored source changes during asynchronous playback startup.
The WebView adapter regression uses the actual WASM audio controller
and a delayed browser player. All 52 Tools Node tests passed.

Tools `b4b9347` calculates preview sheet ranges in the Rust/WASM adapter
after selecting the frame with SceneLogic. Frame zero has a separate
request, and the final sheet is trimmed to the clip duration. WASM build,
Clippy, formatting, 51 Tools Node tests and 54 consumer parity tests passed.

Tools `de5db3a` binds animation metadata replies to the request that
opened the cache entry. A reset discards old replies even if a new
preview requests the same file and movement. The regression verifies
that sheet requests wait for the current metadata. All 51 Tools Node
tests passed.

Tools native authoring checks now pass embedded normal-button routes
through the same shared transition parser as root routes (`a3005ba`, S14).
The authoring check also reports transitions on other widget kinds and
inline Actions on normal buttons. A Python bridge smoke test verified a
valid embedded route and each of those rejection cases.

Tools passes the original Scene file bytes to the shared v1 upgrader when
opening a document (`5e76bcf`, S23). A bridge smoke test supplied a BOM-prefixed
file whose original registry order differed from the parsed draft. The
conversion used the authored order, and a second upgrade left it unchanged.

Tools now composes scroll offsets into preview sprite placement in Rust
(`b745e88`, S09/S12). Drawing and pointer hits share the same offset
composition and axis filtering. The Canvas adapter still applies the shared
clip and projects attached labels under that clip. All 41 Scene preview
tests and WASM Clippy passed.

Tools applies the same Rust scroll position to attached labels before
Canvas projection (`4adf7b1`, S09/S19). The adapter removed its separate
canvas translation. Consumer parity uses the actual sprite draw matrix
and verifies reflected label placement with one disabled scroll axis.
All 56 consumer parity tests and 51 Tools preview and label tests passed.

Tools Canvas previews apply the clip returned with the shared sprite draw
transform (`77eb1db`, S09). The clip covers both the sprite and attached
labels. The preview test verifies their draw order under that clip, and
consumer parity compares the Tools and Client clip rectangles. All 51
preview and label tests and 56 consumer parity tests passed.

SceneLogic exposes `ScrollViewport::place` for adapters that already have
a resolved placement (S09/S12). Prepared Scene frames use it to attach
the clip and apply the enabled axes to both draw and input matrices. All
31 document, drawing and scroll tests and Clippy passed. Using the new
entry point in the consumers requires refreshing their SceneLogic pins.

Tools native button raster selection now uses the same `ButtonVisual`
decision as the WebView and Client (`3300c9e`, S07). The regression covers
idle, a separate pressed image, and press-scale limits. All 57 consumer
parity tests passed.

Tools preview resolves pointer target kinds in Rust from the shared asset
reference, using only the browser hit and the background availability as
inputs (`cd1faac`, S13). The parity suite covers rejected noninteractive hits,
the background fallback, pointer ownership and cancellation. All 98 preview
and parity tests and WASM Clippy passed.

Tools renders the pressed button appearance directly from the shared input
state (`7b4b6c4`, S13). The browser tracks capture ownership for DOM events.
The parity test checks the active visual key and verifies that a stale
layout revision, release or cancellation clears that visual. All 98
preview and parity tests and WASM Clippy passed.

Tools preview now returns the ordered visible layer indices from its Rust
visibility adapter (`17ee75a`, S03/S09/S11). Canvas and pointer hit testing
both consume that list. The parity harness compares the ordered output
directly while exercising group and toggle changes. All 113 Tools preview
and consumer parity tests and WASM Clippy passed.

Tools readiness diagnostics inspect direct and discovered PNG/JPG files in
the shared Scene load plan (`ed0cbc1`, S15/S16). A dependency format error
retains the referring binding's readiness classification. The regression
uses a JPEG with a PNG filename. Python syntax checks passed, but the
image integration test requires Pillow and pytest.

The Tools diagnostics reuse the image format and dimensions check when a
file is shared by direct bindings and atlas or animation dependencies
(`71d77bd`, S15/S16). The atlas extent check consumes the recorded
dimensions. The integration regression counts one image read, but only
Python syntax and diff checks ran here because Pillow and pytest are absent.

SceneLogic's diagnostic plan exposes incremental file checking (S15).
Recording a completed file can add discovered dependencies with inherited
priority, and the next check considers only pending required or prefetch
files. The regression covers an inferred required texture taking precedence
over a declared prefetch and a failed check retiring from the queue. All
29 document and loading tests and Clippy passed. Tools integration awaits
the updated submodule reference.

Tools Scene readiness and preview rendering now use runtime texture
selection for direct atlases, Armature and Widget animation, and particle
textures. Runtime catalog lookup filters unavailable formats and reserved
paths before matching names. The standalone viewer keeps its authoring
fallbacks. The native bridge tests cover filename case folding, exact
directory spelling, and ambiguous texture references. Python preview
integration tests still require pytest and Pillow.

The Tools all-target Cargo check and Client WASM library Cargo check also
passed against the standalone SceneLogic checkout at `fba8c0d` using a
command-line Cargo path override. This verifies compatibility with the
newer core while the checked-in consumer references stay at `2056ddc`.

Tools `e8f173a` tests two overlapping preview transitions through the
editor and the real WASM ticket controller. A superseded response arriving
first leaves the current Scene active and does not cancel the newer
request. The 50 Tools Node tests passed.

Client `1530e812` turns a dictionary path rejected by the shared path
validator into a compatibility failure with the original authored path.
The Scene runtime regression covers an invalid generated path in a
verified build Scene. All 68 Scene runtime tests passed.

SceneLogic now enumerates declared dictionary paths for root and embedded
assets without discarding declarations that a compatibility check must
report. The test covers both toggle states, a repeated button with a
separate plist edge, and an invalid particle plist path. Client still
uses its local enumerator until the submodule revision is updated.

Client `93846744` verifies each direct file once per critical preflight
when multiple Scene bindings or button states refer to it. An atlas sprite
or animation still gets its own binding check because it may require
different data from the same file. The title preflight regression and all
321 combined Client and consumer parity Node tests passed.

Tools `51df984` verifies the editor's actual preview draw and pointer
functions with the real WASM module and a simulated Canvas. It checks
the emitted clip, sprite transform, a hit on the clip edge and rejection
of a pointer path with a sample outside it. All 50 Tools Node tests passed.
Browser raster output is still unverified.

Tools `bab200c` preserves prefetch references when a physical file is
required by another binding. The native diagnostics bridge still emits
one check per path, and the consumer comparison verifies the required
and prefetch uses of a shared file. The native build, Clippy, formatting,
49 Tools Node tests and 54 consumer parity tests passed. The Python
warning display remains unverified here.

Tools `db11147` uses the shared viewport clip to select a wheel target
within the visible Scene. The comparison test covers a scroll group
straddling the canvas edge and preserves each consumer's overlap policy.
The preview WASM build, Clippy, formatting and 54 consumer parity tests passed.

Tools `edd4545` converts browser pointer coordinates to the editor canvas
inside its Rust adapter before applying the shared inverse transforms.
The WASM comparison test now passes a nonzero browser origin and
different CSS scales per axis through the production entry point.
The preview WASM build, Clippy, formatting, 49 Tools Node tests and 54
consumer parity tests passed.

Client `7683b767` now uses the same shared pointer-path evaluator as
Tools for captured Scene controls. Client supplies only the captured
control, preserving its existing overlap and title fallback policies.
The focused input tests, release WASM build, WASM Clippy and 321 combined
Client and consumer parity Node tests passed.

Tools `b85471d` removed the separate single-sprite preview hit export.
The cross-consumer tests now compare scroll clip edges and disabled-axis
hits through the same batched entry point the editor uses for pointer
input. The preview WASM build, Clippy, formatting and 54 parity tests
passed with both consumers pinned to `1530003`.

SceneLogic's load plan can register dependencies discovered during parsing
before the parent is ready. The loading test checks stale tickets, priority
propagation through a shared atlas, and readiness after both the texture and
its parent finish. Client still reports physical dependencies at completion,
and Tools still checks resolved files during its diagnostic pass.

Client `0e125f08` uses the shared Scene plan to start required bindings
and the selected BGM first. Optional prefetch starts after required visual
and audio preparation succeeds and still runs asynchronously. The existing
runtime test now verifies that both image states of the required button are
decoded before either state of an optional button. All 321 Client Node and
consumer parity tests passed. The browser still resolves dependencies of
each binding as it reads the source files.

Client `19f6ffa2` rejects a cancelled preparation before it starts any
asset reads, including cancellation while binding the transition ticket.
The Scene runtime tests passed with the existing `1530003` submodule pin.

After the particle integration merge (`2663f4c`), Client `6588ffba` and
Tools `7bb1254` both build against their checked-out SceneLogic submodule at
`1530003`. Client passed 139 native Rust tests, the release WASM build,
and 321 Node tests including 54 consumer comparisons. Tools passed 49 Node
tests, native and WASM Clippy, and formatting. These checks do not cover
Python/Pillow integration or browser pixel output.

Tools `7bb1254` checks the inferred Armature plist when validating Scene
readiness (S15/S17). The runtime diagnostic uses the real ExportJson
filename and follows Client's fallback rule, including explicit empty
plist lists and optional undeclared PNG companions. Motion import retains
the authored reference list. Tools native build, Clippy and formatting,
49 Tools Node tests and 54 consumer parity tests passed. The Python
file-diagnostic path was not run locally.

Tools `2cc94f5` computes draft window dimensions in Rust using the same
nearest-even tie handling as the validated slice plan (S08). The tests
cover both directions of a half-pixel tie. Tools preview WASM, Clippy and
formatting, 49 Tools Node tests, and 54 parity tests passed. Pixel sampling
remains a host difference pending a contract decision.

Tools `24cd67f` shares the raster conversion of SceneLogic slice patches
between its native bridge and WebView WASM (S08). Both adapters use the
same crop pixels and repeat axes. The existing comparison covers nine,
horizontal and vertical slicing, repeat and stretch and cropped inputs.
Both Tools builds, native and WASM Clippy, 49 Tools Node tests and 54
consumer parity tests passed. Pillow execution remains unavailable.

Tools `d3ee7d1` shares window UV normalization and the existing source
image limit between save validation and native preview (S08). Save
validation also checks the source limit for a window without UV. The
output allocation policy is unchanged. Three native window tests,
54 consumer parity tests and 49 Tools Node tests passed. The Pillow
regression has not run locally.

Tools `7ab5d1a` gives save validation and preview rendering the same
unclipped source dimensions and authored UVs before SceneLogic composes
repeat buttons (S07). The Pillow regression fixture uses an edge whose
source height differs from the repeat strip but whose cropped height
matches it. Two native button tests, 54 consumer parity tests, and 49 Tools
Node tests passed. The Pillow fixture has not run locally.

Tools `8bf8f32` keys normal button rasters by both states and the relevant
appearance fields (S07/S25). The raster endpoint validates both states
before drawing. The editor now requests validation again when the inactive
state changes even if the displayed state is identical. All 49 Tools Node
tests passed.

Tools `297908c` normalizes the preview raster cache parameters in WASM
(S25). It parses them with SceneLogic, sorts object keys recursively and
preserves array order. The production image-cache regression verifies
reuse for reordered UV keys and a new lookup for a changed UV. Tools
preview WASM, Clippy, formatting and all 48 Node tests passed.

Tools `1f04b55` guards preview image cache publication with the owning
request identity (S15/S25). Clearing the cache invalidates both pending
bridge replies and pending browser decodes, even when the next request
has the same raster key. All 47 Tools Node tests and 54 consumer parity
tests passed. The regression controls the asynchronous browser boundary.

Tools `f921a4e` validates Scene names in the create, rename and route
forms using the shared Scene name type (S02). The filesystem adapter
continues to exclude Windows device names. The consumer parity fixture
compares the 120-byte boundary, reserved names and malformed names. Tools
preview WASM, Clippy and formatting, 46 Tools Node tests and 54 parity
tests passed.

Tools `58476bd` uses SceneLogic's duplicate-free JSON parser at the
WebView route validation and resolution entry points (S01/S14). A route
with two destination members is rejected in both Tools preview operations
and Client. Tools preview WASM, target Clippy and formatting, 46 Tools Node
tests and 54 consumer parity tests passed.

Tools `eaec1cd` computes the Canvas raster destination in Rust and reuses
the same local rectangle conversion for hit testing and scroll content
bounds (S09/S12). The fixture compares actual Canvas destination corners
with the Client WebGL plan for rotated and reflected placements. It also
checks a non-centered raster rectangle. Tools preview WASM, Clippy and
formatting, 46 Tools Node tests, and 54 consumer parity tests passed.

Tools `96959ca` uses SceneLogic's content bounds accumulator for scroll
limits (S09/S12). The WASM preview adds a transformed sprite rectangle
directly; attached text still contributes its resolved corners. A
rotated, reflected and asymmetric sprite yields the same limits as the
previous corner-by-corner path. Tools preview WASM, Clippy and formatting,
46 Tools Node tests and 54 consumer parity tests passed.

Tools `1fa630f` and Client `bec2e0ae` use the shared pointer-path
resolver (S09). Tools supplies visible candidates in draw order. Client
supplies the captured target after translating browser coordinates to the
canvas surface. The comparison covers an empty path, interior points and
a path that leaves and re-enters the target. With the committed SceneLogic
pin, both release WASM builds, 54 parity tests, 46 Tools Node tests and
Tools preview Clippy passed.

Both consumers now commit and check out SceneLogic `1530003` through
their local Git submodules. Tools `a78cd33` includes the reviewed
integration merge `2663f4c` on `codex_migration_rust`. Client `0e4d34c1`
records the same pin on `codex_client_particle_integration`. The normal
offline Tools native and preview WASM builds and all 46 Tools Node tests
passed without a Cargo override. Client release WASM also built from its
checked-out submodule, and the Client Node and consumer parity suites
passed 321 tests.

The Gravity particle regression from `codex_tools_particle_parity`
now runs in the primary consumer suite (`075ef3a`, `9e80808`, S15/S18).
All 54 tests passed. The original checkout still has staging-only
SceneLogic gitlinks at `043e8c8` in both consumers. Neither integrated
consumer commit records a Git tree entry for the submodule yet.

Client integration `20031a31` uses the SceneLogic BGM retention rule
(`98a56a2`, S20) at Scene activation. Keeping an active track and keeping a
pending request are distinct decisions. Four SceneLogic audio tests and two
Client native playback tests passed, along with Clippy and formatting.
Live browser playback remains unverified.

The full native Client Rust suite passed 139 tests with SceneLogic
`540f5f4` and Client integration `6ec0e32a`. The two failing fixtures used
incomplete toggle states or atlas source fields. They now supply the
current schema while retaining the dictionary reference and load plan
assertions. Client native Clippy with warnings denied passed.

Client integration `f762edd1` removes the duplicate JSON visitor and
uses the SceneLogic parser for its existing duplicate-free JSON inputs
(S01). Both consumer entry points reject nested duplicate object keys.
The Client release WASM and all 320 Client Node and parity tests passed.
Four native Scene fixtures lacked required button or toggle visual states.
After correcting those fixtures in `25a59385`, all 10 native Scene runtime
tests passed without changing their behavioral assertions.

Client integration `3df23ca8` and Tools integration `d75fbe1` validate
decoded Scene envelopes through the same SceneLogic entry point
(`45e6232`, S01). Client supplies the expected catalogue name. Tools
upgrades legacy input before envelope validation. Both reject the reserved
Scene name. Client release WASM, Tools native build and Clippy, 25 document
tests, and 320 Client and parity tests passed with the local override.

Tools integration `541e746` reads draft show links from SceneLogic
(`6490783`, S03). The strict Scene layout and draft preview share show
event and asset kind detection. Draft previews retain original event
indices and can display assets before name, layer and loading fields are
set. All 25 document tests and 53 consumer parity tests passed. Tools
preview WASM built and passed target Clippy and formatting checks.

The Client integration branch at `8c1596d8` and Tools integration branch
at `a57842f` both built with a local Cargo path override to SceneLogic
`62cc80a`. Client release WASM and Tools release preview WASM built.
The Tools native bridge build, native Clippy and format check passed.
The Client Node suite and consumer parity passed 320 tests in total.
The Tools Node suite passed 46 tests. These builds exercise the same
SceneLogic source but do not verify committed Git submodule pins.

The full SceneLogic Rust suite at `62e0f01` passed all 108 tests. The
`wasm32-unknown-unknown` check, native Clippy with warnings denied and
formatting check also passed. The status table incorporates the consumer
integration evidence for S16, S17, S23 and S25.

Tools integration `a57842f` obtains inferred Armature companion names from
SceneLogic (`ccf3127`, S17) and resolves missing companion types in one
dependency query. Tools retains its PNG fallback, while Client's wire
dependency list uses the shared default plist name. All 11 native export
and 53 consumer parity tests passed. The Python/Pillow path remains unverified.

Tools integration `d9df5bc` delegates external atlas texture selection to
SceneLogic (`59c2b37`, S16). Tools supplies canonical in-root files to the
shared priority resolver. Native bridge tests cover missing, unique,
duplicate and ambiguous matches alongside Client's tier construction.
The native atlas tests, Tools build and Clippy, and 53 parity tests passed.

Tools integration `d416a3d` constructs the atlas page fallback tier with
the same SceneLogic API as Client (S16). The adapter still discovers legacy
page groups before lookup. The consumer fixture verifies that duplicate
paths resolve once and distinct existing pages in the fallback tier are
ambiguous. The native build, Clippy, format check and 53 parity tests passed.

Client integration `8c1596d8` uses SceneLogic to distinguish atlas page
groups from sprite records and to construct the final external texture
fallback tier (S16). The consumer fixture verifies priority and rejection
of a page outside the atlas directory. The Client release WASM build and
66 animation and consumer parity tests passed with local SceneLogic.

Client integration `7b9322a3` applies SceneLogic's atlas restoration matrix
directly to Canvas (S16). The asymmetric synthetic pixel fixture checks
upright corner pixels and transparent padding. The cross-consumer fixture
compares the native Tools crop and origin with the Client WASM matrix.
Client release WASM and the Client Node suite with consumer parity passed
using the local SceneLogic override. Real browser and Pillow output remain
unverified.

Tools integration `993953f` consumes SceneLogic's unpacking rotation
(`a289cff`, S16) when restoring atlas sprites in Pillow. Viewer export,
Scene rendering and generated-source migration use this adapter. The
bridge parity fixture checks both packed directions and unrotated crops.
Five native atlas tests and 53 consumer parity tests passed. Pillow pixel
output still needs verification in the Tools environment.

Tools integration `a1182ee` applies the content-based signature at the
dependency observation boundary (S25). Parsed Widget models can now be
reused after a timestamp-only change, in addition to sheets and bounds.
Four native fingerprint tests and 53 consumer parity tests passed. The
updated Widget regression requires the Tools Python/Pillow environment.

Tools integration `d7a1740` uses file content digests for in-memory
animation sheet and bounds identity even when an existing file's timestamp
changes (S25). The adapter tracks directory and missing-file observations
for resolution changes. The disk cache regression now asserts identical
signatures after a timestamp-only change. Four native fingerprint tests and
53 consumer parity tests passed. The Pillow regression still needs to run.

The S23 bridge regression now scans, enumerates and rewrites one Scene,
including an embedded show image and separate button edge. It verifies
rejection while a file-only window still references generated material,
then verifies that a second rewrite of the converted Scene returns
identical output. All 53 consumer parity tests passed.

Tools integration `e527419` uses the same generated-reference traversal
for preflight diagnostics and SceneLogic's post-rewrite validation
(`9cf27e2`, S23). The adapter reconstructs diagnostic labels and authored
order from JSON pointers. The bridge fixture covers extension fields,
arrays, escaped keys and similarly named non-generated directories.
All 5 native migration and 53 consumer parity tests passed.

Tools integration `93407e0` enumerates migratable image records with the
same SceneLogic traversal that rewrites them (S23). Python derives report
labels and restores authored display order. The bridge test covers escaped
keys, button repeat and separate edges, nested show images, and file-only
windows. All 52 consumer parity tests passed with the local SceneLogic build.

Tools integration `e450886` uses the shared generated-path predicate for
missing Scene-relative images and the shared legacy identifier parser
(`b314916`, S23). An absent digest remains absent through the bridge, so
candidate matching relies on SceneLogic even for a valid all-zero digest.
The filesystem adapter still excludes generated folders during traversal.
All 5 native migration and 51 consumer parity tests passed.

Tools integration `67413c7` obtains legacy RGBA hash headers from SceneLogic
in batches and caches them by restored image size during a migration scan
(S23). The Python adapter decodes images and hashes the RGBA bytes locally.
All 51 consumer parity tests passed, including header order and invalid
dimension rejection. Tools native build, Clippy and formatting passed.

Tools integration `fa0094c` uses SceneLogic's wire control index and direct
button lookup (`1fd3e38`, S24). It no longer constructs a partial Scene or a
temporary mapping per Quest route. The parity fixture checks separate and
combined button and Quest ID errors, including ambiguous embedded buttons.
All 27 shared bindings/document tests and 50 consumer parity tests passed.
Tools native Clippy and formatting passed with a Cargo override.

Tools integration `7d2f1f3` parses each Widget track once per preview batch
and samples using SceneLogic `30c3e96` (S18). The editor keeps its repeat-key
ordering and base fallback for malformed authored fields. The shared
interpolation also serves strict runtime tracks. Fourteen shared Widget and
ExportJson tests, 46 Tools Node tests and 50 parity tests passed. Tools used
a Cargo override; native Clippy and formatting passed.

Client integration `3276aa0d` builds the browser Widget keyframes from
SceneLogic's normalized values and original tween codes (`4fbc677`, S17/S18).
The parity fixture checks sparse transform fields, visibility, fractional
scale and rotation, opacity and preservation of the authored tween code.
All 11 shared export tests and 317 Client and parity tests passed. Client
release WASM, Clippy and formatting passed with a Cargo override.

Client integration `7a1ccd8e` uses the resolved Widget track targets from
SceneLogic `6d3b2b5` (S17/S18). It preserves authored track order and the
original tween codes in its browser model. The parity fixture uses tracks
in an order that differs from the node indices. All 11 shared export tests
and 317 Client and parity tests passed. Client release WASM, Clippy and
formatting passed with a Cargo override.

SceneLogic `21facd1` calculates Widget frame counts and validates the authored
time unit for both consumers (S17/S18). Tools integration `bb22c9b` uses the
result for its preview rate and duration. Client's shared action parser uses
the same calculation. All 11 shared export tests, 317 Client and parity tests,
and 46 Tools Node tests passed. Both consumers built with a Cargo override to
`21facd1`. Tools Python loading and live WebView playback remain unverified.

Tools integration `8da0b59` sends each normalized frame directly to
`FrameGeometry::from_plist_record`, removing the single-entry atlas used to
invoke the shared parser (S16). Client integration `bd6ff331` checks the
Canvas adapter's unrotated and rotated pixel placement with an asymmetric
RGBA fixture and verifies that trim margins stay empty. All 63 animation and
parity tests passed. Tools native Clippy and formatting passed with a Cargo
override. The pixel fixture uses a Canvas test double; browser and Pillow
output comparison remains open.

Tools editor diagnostics now follow the background button's effect binding
from `background.main` (S15/S20). SceneLogic `2150d52` restricts this
dependency to editor inspection. Tools integration `de78c09` covers the
background image and its effect in the same plan. All 25 shared document
tests, 44 Tools Node tests and 50 parity tests passed. Tools used a Cargo
override to the shared source. Clippy and formatting also passed.

Client integration `04c48154` and Tools integration `4be0181` validate
attached Scene effect names through `resolve_attached_effect` (`b934414`,
S20). The same rules distinguish absent, malformed and unknown names while
each consumer supplies its registry. The shared audio contract test, 317
Client and parity tests, 44 Tools Node tests, Clippy and formatting passed
with the Cargo override. Python save and live WebView remain unverified.

Client integration `781f97e9` stores the pressed control reference directly
in the shared pointer state (S13), using the active-press API at `c7067e5`.
The browser still reports hit geometry and Scene/layout freshness. The two
shared input tests, three Client native input tests, and all 316 Client and
consumer parity tests passed. Release WASM, Clippy and formatting also passed
with a Cargo override to the shared source.

Tools `700bc44` passes the canonical reference and editor instance key
separately when beginning a preview press (S13). The integration branch
`a3f7825` stores that key in the shared input target and uses its move/release
checks. Parity tests use editor-form keys, distinguish an embedded button
from a root button with the same reference, and exercise animation presses.
The pinned Tools branch passed 40 Node tests and the 50 parity tests. The
integration branch passed 43 Node tests and the same parity suite with a
Cargo override. Tools WASM Clippy and formatting passed.

The consumer parity suite exercises scroll groups with both button commands
and a toggle owner (S11/S12). The Client and Tools WASM adapters agree on
confirmed hide/show precedence while the toggle is switched on and off. All
50 parity tests passed with the integration binaries. The initial state of a
group with only a normal button trigger still needs a specification decision.

SceneLogic `106fea7` shares toggle image validation across document decoding
and dependency collection (S04/S10). Client integration `6ea657e5` and Tools
integration `91ed1ac` reject missing or extra states using that validator.
The 24 shared document tests, 315 Client and parity tests, 43 Tools Node
tests, Clippy and formatting passed. The consumer builds used a Cargo
override to `106fea7`. Tools Python save and live WebView were not verified.

Client integration `6438a34b` applies shared button appearance validation
at Scene load to ordinary buttons as well as the repeated or scaled variants
(S04/S07). Malformed states report the asset reference before image I/O. An
ordinary button with valid idle and pressed images is accepted, while an
extra state and missing pressed-state UV are rejected. All 315 Client and
parity tests passed, as did the release WASM build, Clippy and formatting,
using a Cargo override to SceneLogic `b20978f`.

Client integration `f2cdc770` and Tools integration `77760c7` use the shared
button visual selector (S07/S09). Tests cover the pressed image without a
scale and a scaled idle image with independent hit geometry. Two shared
button tests, 314 Client and parity tests, and 42 Tools Node tests passed.
Both consumers passed WASM Clippy with a Cargo override to `0846cc9`.
The consumer parity suite also compares pressed sprite positions for four
flip combinations, three scales, and the separate pressed image. It checks
the Client draw output against Tools canvas positions and checks that the
Client input transform keeps its unpressed dimensions. All 49 parity tests
passed using the rebuilt integration binaries.

The paired consumer verification was refreshed on parity branch `5f5a142`
with the latest Client and Tools integration commits. The 129 Client Scene,
animation and parity tests and 42 Tools Node tests passed. See
[the test report](test_report.md) for the corrected Client startup fixtures,
full Node suite results and the submodule verification limits.

Client `9e739831` (integration branch `8fb9e6c3`) starts loading selected
initial BGM before optional prefetch (S15/S20). Its existing criticality
still controls whether a terminal failure prevents the transition. The
release WASM build, Clippy, formatting and 127 combined tests passed on
`codex_alpha_version`; the integration branch received the same patch.

Tools integration `f7aedcc` uses the shared partial load diagnostics (S15).
A malformed dependency is reported alongside the other required files. BGM
selection still considers all declared registrations, so rejecting an invalid
file does not select a different track for automatic playback. All 42 Tools
Node tests and 49 parity tests passed with the Cargo override, as did native
Clippy and formatting. Python file checks and live WebView remain unverified.

Tools integration `e9b54e8` uses the shared initial file-level plan for
readiness diagnostics (S15). The plan promotes visible assets to required,
retains hidden prefetches, and deduplicates shared files. The full native
SceneLogic suite, 41 Tools Node tests, 49 parity tests and Tools Clippy passed.
The Tools verification used a build-time override to SceneLogic `d79ca7c`.

Tools `f27ec4b` (integration branch `4db419f`) validates authored button and
background transition objects through shared `TransitionBinding::parse` in
one batch (S14). The file boundary continues to reject Windows reserved names.
All 40 Tools Node tests and 49 parity tests passed at the installed pin. The
integration bridge also passed the 49 parity tests with a Cargo override.
The Python save route and browser tests remain unverified in this environment.

Tools `2a1c7ac` (integration branch `5254440`) applies the current Scene JSON
schema's 120-character name limit at save, rename and destination checks.
The native SceneID validation now uses the same `SceneName` as Client (S02).
All 40 Tools Node tests and 49 shared parity tests passed, including the 120
and 121 character boundary. Tools native Clippy and formatting also passed.

Tools integration `99fa794` delegates SceneID index checks to
`SceneIndex::from_digests` (`a3b2736`). The bridge keeps the input order for
successful results. The two native index tests, 41 Tools Node tests and 49
shared parity tests passed. Tools Clippy and formatting also passed with a
build-time override to the shared source.

Tools `f7a30e6` (integration branch `16729ff`) retains the order of the
renamed asset, scroll group or audio registration when applying a shared
edit (S22). The Node probe covered the actual native image rename and
scroll-group rename/delete before applying the editor's order restoration.
The Tools Node suite now checks that both registration and drawing keep the
renamed asset in place. All 40 tests passed on `codex_migration_rust`
(`4c5731a`) using the installed submodule and on the integration branch
(`ecb9bee`) using a build-time override to SceneLogic `80803ca`.

Client `4ef3d7e1` (integration branch `c86ecef1`) validates authored normal
button scroll commands during Scene preparation, including non-array events
(S11/S12). The parity regression verifies rejection at the Client prepare and
dispatch boundaries and the Tools save and preview boundaries.

Client draft `88d433a7` delegates authored-transition permission and one-time
delegation decisions to `ActionTransition` (S14/S24). Its WASM regression
covers missing permission, duplicate delegation and completion, and failed
and successful Action results.

Client draft `fe2848d4` delegates pre-commit checks for the pending ticket,
distribution identity, prepared Scene and critical readiness to the shared
transition controller (S14). The WASM regression shows that invalid readiness
revokes a previous verification while leaving the pending ticket available.

Client draft `b082ddda` uses the shared `RouteEvaluation` for asynchronous
conditional routes and parses each definition once (S14). Parity tests verify
that a reply for another condition leaves the request pending and that a
completed route ignores later replies.

Tools `616b402` (integration branch `b20e4a8`) cancels a preview press if
browser pointer capture fails (S13). A Node probe with the production pointer
handler and WASM input state verified that the failed press cannot activate
and the next pointer can start a new press.

Tools `7f04098` (integration branch `dacddf6`) clears a normal-button press
when the preview accepts a wheel gesture, including at a scroll limit (S13).
A Node probe called the preview wheel handler with its real WASM input state
and verified that releasing the cancelled pointer does not activate it.

Client draft `6fce23ef` checks the shared normal-button state pair before
opening image files in startup preflight and on-demand loading (S07/S15).
The regression verifies that an extra state triggers neither a file read
nor an image decode.

Shared button appearance validation requires exactly `idle` and `on push`
for ordinary image buttons as well as repeated or scaled buttons (S04/S07).
Tools draft `511e55d` runs that validator on all normal buttons during Scene
validation. The native check accepts ordinary states with UV and reports an
extra state or omitted UV.

Client draft `58ab8b9c` and Tools draft `aeab09e` use the shared ExportJson
particle reference extractor (S15/S17). Tools' motion import now reports
plist dependencies declared only on displays, in the same order as its
preflight command. Client retains malformed entries for load diagnostics.

Client draft `8ee4f5ab` resolves the texture and prepares the emitter in one
WASM plist parse (S15/S18). The runtime passes embedded bytes to the image
decoder without a separate gzip validation pass. The regression requires
embedded data when the Scene explicitly declares an embedded texture.

Client draft `9a4256dc` includes referenced particle plist bytes in its
ExportJson structure fingerprint (S25). The WASM suite checks the framed
input, rejects a model after its emitter changes, and confirms that external
texture changes are outside this structure fingerprint.

Tools `2092dd3` (integration branch `b64fbd1`) shares a bounded gzip reader
between its atlas and particle image loaders (S15/S18). Like Client, Tools
reads concatenated members and rejects truncated later members. A local probe
covered both loaders with a stub at the unavailable Pillow boundary.

Tools `a5149d0` (integration branch `3861172`) fixes the embedded particle
image decoder's input binding (S15/S18). A Python probe verified that raw,
gzip and Base64 PNG inputs all reach the image decoder. The pixel regression
needs pytest/Pillow. A headless Chrome launch could not initialize Chromium's
GPU process in the current sandbox, so real browser rendering is unverified.

Particle visibility checks the bone's display index range before emission
timing (S18). Client `a0191642` and Tools `991591a` use this rule on their
integration branches. The playback regression in Client and the native
Tools probe both cover an out-of-range key followed by a valid emitter.

Client draft `7924e124` and Tools draft `7ac5770` share the particle texture
path rules (S04/S15/S18). The local Tools probe covered nested texture paths,
embedded priority and rejection of directory traversal. Client's WASM suite
verified canonical plist-relative lookups and rejection of invalid paths.

Client draft `373aa37d` (`codex_client_particle_integration`) draws the
shared Gravity samples through the Armature playback path (S15/S18). Its
WASM regression covers resolving a declared external texture, emission,
hide/show restart, color, blend, and bitmap disposal. Client draft `9fb726a7`
discloses the limited Gravity rendering in Settings. This Client integration
needs the newer submodule pin. For embedded images, Client inflates gzip in
Rust and delegates decoding to the browser bitmap API. A portable TIFF
decoder and real browser rendering verification remain open.

Tools draft `0e436e2` (`codex_tools_particle_integration`) replaces Python's
Gravity sampler in Armature previews and sprite sheets with the shared Rust
sampler (S18/S25). A native build using the current SceneLogic locally passed
the 49-case consumer suite with regression `bd1dc93` on
`codex_tools_particle_parity`. Adoption on the main Tools work branch needs
the newer submodule pin. Live preview verification also remains open.

Armature particle draw parts round half-byte bone tints to even, matching the
Tools raster before color modulation (S18). The shared frame regression covers
both rounding directions at exact ties.

Tools `938f65a` watches a missing particle texture at its configured path so
adding the file to an existing nested directory invalidates the cached model
(S15/S25). A local probe verified the missing, created and replaced states.

ExportJson Armature draw keys use the same blend-factor validation as
particle emitters and Scene draw parts (S18). Client `f2db242a` verifies
draw order, RGBA tint and blend changes through the WebGL adapter calls.

Client `5061d90f` prepares particle plist references in Rust and reports particle
poses using the bone transform before sprite skin (S17/S18). The external
texture preflight consumes those references. The regression covers an explicit
plist overriding the display name and a particle display with a sprite skin.
Client runtime emission and drawing are still pending.

Unknown Armature display kinds are skipped by the shared render pose and the
Client loader and pose (`2915984f`), matching the Tools renderer (S17/S18).
The tests exercise an unknown display next to visible sprites through the
Client playback entry point and the shared ExportJson render pose.

The shared Scene draw planner can bind a sampled Armature particle display
to its resolved texture (S18). The Scene frame test now starts with an
ExportJson pose and checks the resulting WebGL quad data, including its scroll
clip, order, RGBA tint and blend factors. Client adoption remains pending.

Tools `2b4200e` canonicalizes the SHA-256 identity used for BGM retention
in the native bridge and preview WASM (S20). All 48 shared consumer tests
passed, including case-insensitive comparison in both Tools paths.

Tools `00443c8` binds pending preview routes to the source Scene draft's
identity and revision (S14). In-place edits and replacement through undo
invalidate a pending load; a fresh request still opens the destination.
The combined Tools and consumer-parity suite passed 87 Node tests.

Client `9fedeaef` resolves external particle textures in animation file
probes (S04/S15/S18). A particle display reads its declared plist through
the shared parser, treats `textureFileName` as relative to that plist and
checks the resulting file through the existing asset resolver. The tests
cover presence, missing files and invalid parent-relative references. The
release WASM build, Clippy and 125 combined Node tests passed. Runtime
particle drawing remains open.

Client `5d172781` extracts declared embedded particle textures through the
shared plist parser and decodes them during animation preparation (S15/S18).
Successful bitmaps belong to the animation's resource lifecycle. File-only
probes retain their read and compression verification without decoding.
The release WASM build, Clippy and combined 124 Node tests passed. The Node
bitmap stub checks inflated PNG bytes and disposal. Particle display sampling
and live browser decoding are still unverified.

The shared Armature pose carries particle emission time and the unskinned
bone matrix for particle displays (S18). The ExportJson test switches from a
visible sprite to a particle display, hides it and shows it again. Emission
continues across the visible switch and restarts after hiding. Nineteen
animation and ExportJson tests, the WASM check and all-target Clippy passed.
Both consumers still need to call the typed pose path for particle drawing.

Gravity particles can now enter the shared Scene frame as animation parts
(S18). The native raster request and the Scene frame use the same byte tint
composition. The frame test samples a Gravity emitter and verifies its
projected quad, tint, blend and order before the attached label under the
same scroll clip. The 30 animation and document tests, WASM check and
all-target Clippy passed. The consumers still need to use this connection.

The shared Scene frame can compose evaluated animation parts and ready
label textures in the same draw plan (S18/S19). Parts retain their order,
normalized tint and blend pair, inherit owner placement and scroll offset,
and share the owner's scissor with attached labels. The 23 document and
drawing tests, WASM check and all-target Clippy passed. The Client and
Tools renderers still need to adopt this API.

Client `876a7910` requires a verified preparation ticket before it can commit
through the shared Scene controller (S14/S15). A failed check against the
current distribution revokes verification. A staged transition that reports
success without publishing is rejected and disposes its prepared resources.
The 16 native tests, Client release WASM build, Clippy and 112 Node runtime
and consumer-parity tests passed.

Tools `2d8198d` retains BGM across preview transitions without retransferring
identical audio bytes (S20). The native bridge verifies the candidate digest
and the WebView checks that its player is still active before using the
shared retention decision. A player that stops while the request is pending
triggers a full audio request. The native audio probe and 86 combined Node
tests passed.

Tools `e78388f` and SceneLogic distinguish a missing legacy image digest
from a verified all-zero identifier (S23). Missing digests remain usable
for exact RGBA matching. Tools uses a bridge guard for the installed pin;
the current crate models absence directly. The native Tools build, Clippy
and 86 combined Node tests passed.
Tools `52da068` constructs the legacy digest using the shared field's
type, so moving from the current array field to the optional field needs
no manual conversion. The Tools build, Clippy and all 47 consumer contract
tests passed at the installed pin. The newer pin is still unverified in
the consumers.

Tools `6077707` uses its Scene save path rules when opening a saved Scene
in preview (S02/S14). A direct Python probe read a valid v2 file through
the Rust bridge and rejected five invalid names. The current specifications
describe the name pattern but do not settle the 120-byte Client and
128-character Tools limits.

Client `5bde8275` shares concurrent physical reads of canonical paths from
the same material revision (S15/S25). Integrity checks, cancellation and
readiness reports still belong to each binding. The runtime test verifies
that cancelling one binding leaves the other read usable, and that a new
revision starts a separate read. All 65 Client Scene runtime Node tests
passed.

Tools `0372d45` derives WebView text raster cache keys from labels validated
in Rust (S19/S25). The key uses the project font, text, size and decoded RGBA.
Moving labels or changing hex letter case retains the cached raster, and
invalid labels never enter the raster queue. The Tools WASM build, Clippy
and combined 86 Node tests passed.

The shared Scene frame can append prepared attached-label textures after
their owners (S19). The labels use the same validated definitions as font
dependency extraction and follow owner visibility, reflected offsets,
pressed scale and scroll clipping. The document test verifies a ready label
after an unavailable slot and its projected edges. The 21 document tests,
WASM check and Clippy passed. Native font rasterization and consumer wiring
remain open.

Client `698bf888` supplies one clock timestamp for every animation in a
draw (S18). The Node regression uses two ready placements and the real
Client WASM clock, verifies that each starts at zero and checks that their
samples use the same timestamp. All 64 Client Scene runtime Node tests passed.

Tools `07f98a4` starts each preview placement's animation clock on its first
ready frame (S18). A later placement sharing a cached sprite sheet starts at
frame zero while the first placement continues. The combined Tools and
consumer-parity run passed 86 Node tests.

Tools `8e3b580` checks the shared visibility result when deciding whether a
preview animation frame needs redrawing (S18). The regression exercises an
embedded animation in a Scene with no root animations. The Tools and
consumer-parity Node suite passed 86 tests.

Tools `b2b564c` uses SceneLogic material revision comparison before accepting
a finished sprite sheet (S25). Timestamp-only file changes preserve a sheet
when its contents and watched directories match. Changed bytes or directory
watches still invalidate it. Three isolated Python cases exercised the native
bridge and the targeted Node revision contract passed. The Pillow/pytest
integration test was updated but could not run in this environment.

Tools `20fe121` keeps valid Scene audio rename and deletion in the Rust edit
transaction (S20/S22). Its bridge covers nested background button sound
references while the installed pin predates the corresponding shared fix.
The native edit contract verifies both that field and normal button sound
references, including prefetch changes. Native build, Clippy and 85 combined
Node tests passed.

Client `43c1387a` restores first-download preview scheduling (S15). It uses
the shared Visible stage to prioritize display dependencies. The earlier
prefetch change failed the existing Scene view contract by scheduling hidden
assets in this preview. All 16 Client Scene runtime, view and static-source
tests passed after the correction, along with the WASM check.

Tools `1b1f3ca` builds the saved-preview layer order and resource diagnostics
from one validated Scene layout (S03/S15). The Python host still checks actual
files and displays any load-plan errors as warnings. The consumer contract
compares preview diagnostics with the standalone validation operation.
The native build, Clippy and combined 84 Node tests passed.

The shared SceneFrame exposes the Tools frontmost-visual pointer path
alongside Client's interactive hit list (S09/S13). The frame test covers an
inclusive clip edge, a path that crosses another visual and returns, and an
image overlapping a button. Tools still needs to adopt the shared path
with a newer pin. The 21 document tests, WASM check and Clippy passed.
Tools `d39e34e` preserves valid preview hits and their original layer indices
when another draft placement has invalid geometry. The existing overlapping
clip contract now covers a malformed placement in the middle of the batch.
The Tools WASM build, Clippy and combined 84 Node tests passed.

Client `5feb0bb1` delegates duplicate Scene names to the shared index
verifier (S02). Browser preflight and runtime registration use the same
adapter, and a rejected replacement preserves the active index. The 12
targeted Client tests, WASM check and targeted Clippy passed.

Tools `f4a2be7` uses the shared font byte limit when reading project fonts.
Its native and WebView adapters now reject missing and extra attached-label
fields consistently with Client (S19). Both Tools builds, Clippy and the
combined 84 Node tests passed. The Python font raster tests require Pillow
and pytest, which were unavailable in the local environment.

Tools `369ab08` applies the validated SceneLogic layer order to drawing,
input and scroll membership in saved Scene previews (S03). Drafts still use
the editable WASM layout. The cross-consumer test checks the saved preview
against Client for nested absolute layers. The combined Tools and
consumer-parity run passed 84 tests, and the Tools bridge passed build and
Clippy.

Client batches content invalidations for the active Scene. A visual with
multiple changed dependencies reloads once per batch, unrelated visuals
remain loaded, and the audio adapter invalidates each affected binding
once before replacing the selected BGM (S25).

Tools checks the shared load plan when opening a saved Scene in preview.
Missing or invalid game resources are shown in the preview diagnostics
without rejecting an otherwise valid preview. Superseded requests cannot
publish their warnings (S15).
SceneLogic exposes a diagnostics-only load inspection that keeps valid
resources when another registration is incompatible with the game.
Runtime preparation still rejects the document on dependency errors.
Tools needs a newer pin to use the partial inspection (S15).
Invalid attached labels also leave other valid font dependencies visible
in diagnostics, including valid labels on the same owner (S15/S19).

Tools' Scene save checks extended button states with the same appearance
parser as Client. The authoring path checks primary images, repeat strips
and independent caps, while retaining generated-path inputs for migration
and field-specific draft diagnostics (S04/S07).
Tools also passes authored raster references and their UVs to the same
image source parser as Client. The parser applies authoring format
capabilities for Tools and validates explicit atlas storage (S04/S06).
Tools save validation now applies the file-aware UV and slice checks to
embedded toggle children as well as roots. A cropped source that cannot
fit its authored slice borders is reported at the child's event path (S06/S08).
The same traversal now checks embedded image source contracts, animation
references and authored placement fields even without a UV crop (S03/S04).

Isolated builds of committed Client and Tools sources with a common
SceneLogic `d5f7a6b` passed 145 combined contract and consumer tests.
The test report records the exact source revisions. The staged submodule
references still require an update in both consumer repositories.

Tools save validation, the viewport edit dialog and saved Scene preview
loading now use the shared width and height limits. Both adapters accept
the inclusive 1..7680 by 1..4320 viewport dimensions (S12).
Tools save validation builds its scroll membership index with the same
shared function as Client. Rejected drafts still list individual missing
or duplicate references using the editor's diagnostics (S12).
Tools uses the shared document transaction for creating, updating,
renaming and removing scroll groups. Edits to incomplete drafts retain
the editor's existing repair path (S22).
Finishing a viewport drag also commits through that transaction. The drag
edits the group center only, with a single Undo entry, and discards a
completion if the edited Scene changed while it was pending (S12/S22).
SceneLogic supports inserting a root registration with explicit loading
flags. It checks for collisions with embedded assets, appends visual
roots to the authored order and validates the resulting layout. Tools'
asset creation dialog requires a newer pin to adopt it (S22).
Animation bounds and scroll content can use the same world-space bounds
accumulator. The accumulator accepts rotated and reflected draw rectangles
before clipping or applying a scroll offset. Animation framing uses it in
SceneLogic. Consumer scroll adapters require a newer pin to adopt it (S12/S18).

Client animation startup emits its qualified SE intent from the shared
animation clock's first sample. The browser still queues it until the Scene
commits and handles playback. Repeated draws and foreground changes do not
re-emit the startup intent (S18/S20).
For accepted pointers, Client also resolves the sound reference from the
Rust Scene view using the same qualified-name API. The browser forwards
that intent only after the shared input machine accepts the release and
the Rust runtime admits the activation. Duplicate activation IDs reuse the
first result without replaying the SE (S20/S24).

Tools' Armature and Widget model caches use shared revision comparison
when dependency metadata differs. A file timestamp change with identical
content can keep the cached model. Resolution directory changes, missing
files and changed ExportJson or material bytes invalidate it (S25).

SceneLogic can project source pixels through the same animation quad
used for bounds and draw planning. It handles UV cropping and independent
reflections, while preserving the authored pivot. Tools CPU and GPU
preview adapters require a newer pin to adopt the pixel mapping (S18).

Tools' preview route requests use the same transition ticket controller
as Client. A newer preview request supersedes a pending request. Tools
validates the destination identity before BGM preparation and commits
only the current ticket when the destination is ready (S14).

Client and Tools pass coalesced pointer samples to Rust in one request (S13).
Client checks the pressed sprite's idle placement. Tools resolves its
frontmost visible candidate at each point with shared placement and clipping.
Both cancel a normal button press on an excursion even if the pointer returns.
The Tools startup HTML embeds the updated preview WASM, and its bundled module
passed the excursion check in Node. Native WebView interaction remains open.

The S18 frame sampler now reports the first-cycle boundary with the selected
frame. Consumers can stop one-shot playback or detect a completed loop from
the same unclamped clock sample after upgrading the pin.

S19 now exposes a shared Scene raster budget for callers that measure and
deduplicate text rasters. The existing Tools total is enforced at the same
inclusive limit. Consumer budget counters still require a newer pin.
Tools integration `d66f2bf` uses the shared budget across batches of font
measurements. The native bridge regression covers an invalid raster, the
exact total limit, and the first raster that would exceed it. All 41 Tools
Node tests and native Clippy passed with a build-time override to `93177d0`.
The Python launcher was inaccessible during this run, so the save route and
real font measurement remain unverified.
The shared raster key uses the same appearance fields as the current Tools
cache and save-time budget. It separates label attachment from raster
identity and compares decoded color bytes. Tools integration `3213ca3`
uses that key for both preview caching and save-time measurement deduplication
(S19). The native bridge and preview WASM return identical keys for changes to
offset, color spelling and font size. All 41 Tools Node tests, 48 shared parity
tests and the Tools native and WASM Clippy checks passed with a Cargo override.
Tools save validation now rejects a `texts` field on background, BGM and
SE registrations, including an empty array. This matches the Client's
shared document validator. Tools now extracts valid labels and font styles
directly through that validator for complete v2 layouts. It still walks
incomplete authoring drafts and rejected labels to report field-level
diagnostics (S19). Opening a saved Scene for preview also validates attached
text on the shared layout before passing the original Scene data to WebView.

The shared frame planner selects idle, pressed image or scaled idle through
the common button appearance API (S07/S09). Press scaling affects the draw
transform only. Client and Tools require the newer pin to use this selector.

SceneLogic now resolves the image source for a particle plist (S15/S18).
It prefers declared embedded bytes, then a supplied relative image, then
the authored textureFileName. Paths are checked before host I/O.
The consumer pins still use the existing embedded-only shared extractor.
Client keeps verified particle plists out of the atlas loader even when
the ExportJson also lists them in config_file_path.

Tools preview resolves an explicitly entered test condition through the
same route resolver as Client (S14). It loads a matching destination
into the preview canvas through a read-only bridge. The editor document,
unsaved changes and Undo/Redo stay separate. A return control reconnects
the canvas with the edited Scene, and a late response cannot replace a
newer preview.
Tools background buttons use this same preview route. A destination
read failure leaves the last preview visible.
Before returning a destination, the native bridge validates its Scene envelope,
draw layout and normal button routes, including embedded buttons, through
SceneLogic. Legacy destinations are upgraded in memory.
Tools preview validates and resolves each requested route in one WASM call,
returning the validation reason or selected destination before navigation.
SceneLogic can own a validated transition across asynchronous condition
requests. Each answer advances the authored order once and a match completes
the evaluation. Client adoption requires the newer submodule pin (S14).
Client startup and runtime reference diagnostics collect normal and embedded
button routes from the same shared draw layout (S03/S14).
Client view visibility and toggle staging pass borrowed runtime models to
the shared visibility graph without serializing a temporary Scene (S10/S11).
Toggle staging computes both visibility states with one graph. The Client
applies only changed toggle flags after the required resources are ready.
Normal button scroll commands read the registered button and its group from
the Rust view. They use the shared visibility result and command validation
before applying any changes (S12).
Tools native validation and preview WASM use the same scroll command adapter.
A malformed event list stops the button before sound and transition execution.
Tools releases browser pointer capture when SceneLogic cancels a press on
pointer exit, when interaction is disabled, or when the preview is replaced.
Client pointer movement also delegates cancellation on exit or stale Scene
context to SceneLogic and releases capture using the returned pointer.
Client passes disabled physical hits through to the shared input selector.
They block the background fallback without becoming eligible button targets.
SceneLogic can retain owned control identifiers for a press and compare the
current hit with that identifier on movement and release (S13). Using those
entry points in the consumers requires the newer pin.
The Tools WASM adapter compares the current and pressed references in Rust
before calling the shared pointer state machine at its current pin.
Client Scene parsing validates BGM and SE registrations through the same
runtime audio bindings as the Tools load-plan diagnostic (S20).
The shared load plan resolves authored SE names against those bindings and
rejects malformed values as well as unknown names. Existing Client and Tools
adapters need the newer pin to use the same attached-effect lookup.
Client startup uses that layout to validate root order and loading flags.
Title filtering gets the original draw order from the shared layout before
reindexing the surviving embedded assets (S03/S22).
Client startup enumerates files, atlas sources, animation sources and unresolved
sound registrations in one pass through shared layout nodes (S03/S04/S15).
Client dictionary compatibility derives ordered critical bindings from the
validated Scene and resolves remaining sources through the same layout nodes
as view preparation (S15/S25).
Tools validation checks the structure of planned ExportJson and plist files
through its shared readers. Warnings identify the affected file, referencing
assets and whether it is needed for initial display or prefetch (S15–S17).
Atlas checks also resolve external textures through the same candidate order
as the viewer, including grouped page names. This check needs no raster decode.
Tools motion asset inspection uses that texture selection. Its diagnostic
sprite extractor also uses the viewer's shared frame and restoration plans.
SceneLogic exposes its plist coordinate parser separately. It accepts spaces
around numeric components and rejects spaces or braces inside a number.
Tools still uses its current legacy numeric adapter at the pinned revision.
For ExportJson files, the native bridge enumerates declared Armature and
Widget dependencies through SceneLogic. Tools checks whether each resolves
inside the project assets and includes missing references in the warning.
Tools motion asset inspection also uses the native ExportDocument reader
and its declared dependency list, with the existing 24 MiB authoring bound.
The Tools viewer receives the parsed document and its family in one native
call for both direct Armature loads and Armature/Widget dispatch.
SceneLogic exposes the Armature playback duration calculation separately
from timeline parsing. It preserves the authored duration on the model
and applies end-exclusive fallback to the display duration (S17/S18).
Client integration `49cc23f0` and Tools integration `e6f04d9` use this
calculation for normal playback. Client keeps the raw authored duration for
hit timing. Tools retains its legacy input conversion, the one-frame default
for missing `dr`, and its preview ceiling. All 317 Client and parity tests,
45 Tools Node tests, Clippy and formatting passed with a Cargo override.
Tools Python parsing and live WebView playback remain unverified.
Client now enumerates dependency fields via the same ExportDocument API,
retaining its existing default atlas and explicit image acquisition behavior.
Client animation loading and display-model preparation derive dependencies
from the first parsed ExportDocument, without reserializing the model back to
Rust. SceneLogic also accepts already validated JSON for adapters that receive
an owned document value.
SceneLogic uses one scroll event decoder for command execution and reference
updates. It exposes affected event slots for Tools draft edits (S12/S22).
The Tools adapter still projects slots into a Scene at its current pin.

Tools submits preview hit candidates in draw order as one WASM request
(S09/S13). The adapter returns the frontmost candidate admitted by the
shared placement and scroll clipping rules. The comparison covers
overlap and excludes a clipped foreground candidate.

Client now submits the frame's ordered sprites and animation parts in
one WASM call (S09/S18). SceneLogic plans geometry and clipping for each
entry. The WebGL adapter retains image handles and uploads the vertex
segments in the same order, skipping clipped entries.

Tools derives its persistent sprite-sheet key from the same captured
content digests as the in-memory job (S25). The worker compares the
current source signature with the captured signature before publishing.
Tools also keys its shared ExportJson family results by the digest of the
exact bytes passed to the parser, including replacements with unchanged
timestamps and sizes.
Tools binds each cached Armature or Widget model to the ExportJson bytes
actually passed to the shared parser. It checks that source signature again
before associating the loaded model with the observed dependencies.

Tools generated-source migration reuses the frame geometry from its
SceneLogic pre-scan when opening a relevant atlas (S16/S23).
Pixel decoding, restoration and migration diagnostics stay in the host.
SceneLogic exposes the legacy RGBA hash header separately so the Tools host
can hash restored pixels without sending them through the native bridge (S23).
Tools adoption requires the newer submodule pin.
SceneLogic enumerates the exact generated image positions its rewriter can
convert, including nested button parts and escaped JSON pointers. The Tools
candidate scan still has its own position traversal at the current pin (S23).

Client reference checks and animation playback share the same Armature and
Widget model preparation (S15/S17). Both visit the shared parser's node
bindings and validate the same particle and image dependencies.

Client delegates supplied SceneID verification to the shared index (S02).
The adapters retain the existing integer wire check and static source
normalization for integral JSON numbers.

Tools preview now uses the shared structural hide evaluator for valid
toggle targets (S10/S11). Unvalidated drafts retain editable behavior
for embedded or self-targeted hides. This still uses the editor's scroll
group activation policy.

The shared audio controller can cancel one pending BGM ticket while
retaining the playing track and active effect reservations (S20).
Cancelling an older ticket leaves its replacement pending. The hosts
still clear their pending BGM through the APIs at the pinned revision.

Client atlas loading uses the binary and XML SceneLogic readers for both
embedded image bytes and external lookup priorities (S16). The retired
JSON texture selector and its parallel bounds checks were removed.
For an external atlas, the Client adapter now identifies grouped pages
directly from the parsed plist without serializing its frame registry.
SceneLogic exposes that page detection and builds the final candidate tier
from authored filenames. The current consumer pins still use their own
adapters to assemble this tier.
The Tools native bridge resolves candidates within the atlas directory and
uses SceneLogic to reject distinct matches in the first available tier.
The Python viewer retains explicit file selection and image decoding.
Tools now passes embedded particle texture fields through the same
SceneLogic extractor as Client (S15). Armature preparation reuses the
parsed plist for both dependency inspection and raster loading.

Client composes animation part placement with the owning Scene transform
and applies the shared scroll offset in one Rust call (S09/S12/S18).
The browser supplies the resolved image handles and local part geometry.

The shared transition controller exposes the same ticket, distribution and
readiness checks for host preflight and commit (S14). A successful preflight
leaves both the active and pending tickets intact. Client preflight still
uses the adapter's local checks at the pinned revision.

The shared initial load stage combines initially visible requirements and
entry prefetches in one file-level plan (S15). Visible references promote
their dependencies to required while hidden prefetches remain optional.
Tools still combines two plans at the pinned revision.

Tools includes file content digests in the Armature and Widget model and
sprite-sheet memory cache keys (S25). It still tracks directory metadata
to detect newly available dependencies. The disk cache continues to use
the shared pose fingerprint framing and uses a new raster cache version.

Tools Scene raster requests and sprite sheets pass Widget keyframes to
the native bridge once per frame batch (S18). SceneLogic samples each
selected segment. The Tools adapter preserves repeated frame IDs,
stepped visibility, and the existing hold rule for unsupported easing.
Tools Scene raster requests also pass Armature rest transforms and keyframes
to the shared pose evaluator (S18). Tracks with negative key times still use
the Tools sampler at the pinned revision. SceneLogic now exposes
`Timeline::from_legacy_export` for finite, ordered key times including preroll
and duplicate timestamps. Client's strict timeline constructor keeps its
existing nonnegative, unique-key validation.
The shared timeline also interpolates tint for raster output. The Tools adapter rounds 8-bit channels to even at ties. The shared pose also selects the display index, depth offset and blend factors as stepped values. The rasterizer reports invalid authored blend factors only when drawing the affected sprite.
Tools uses the shared Cocos transform and affine composition to attach the
selected sprite skin to the bone. The adapter supplies authored and manually
reflected skin scales and keeps particle displays on the unskinned bone matrix.
Client Armature and Widget draw batches use the shared sprite geometry
for pivot placement and cropped horizontal UVs (S18).
Tools computes Scene Armature preview bounds with the same sprite geometry
and transformed corner bounds. The camera keeps its existing sampling
schedule, minimum size and padding.
Client Widget loading also uses the shared ExportJson model for node bindings,
asset references and child draw order (S17/S18). It uses the common Widget
action parser for timing, loop flags and track validation. The adapter
serializes the validated tracks in authored order for the existing browser model.
Client Armature import uses the shared skeleton to validate parents and
compute the evaluation order. Authored bone indices and display metadata
remain available in the browser model (S17/S18).
Client runtime condition registration uses the same name validation as
authored Scene route validation in Client and Tools (S14).
The Tools transition dialog also uses that validator for its condition rows,
including field-level errors and duplicate conditions.
Client Scene input and Tools preview now decode scroll group commands
through the shared Scene parser before applying them atomically (S12).
Client prepares scroll groups through the shared binding and membership
validators and keeps the validated viewport for drawing and scroll updates.
Tools preview derives scroll membership from the same shared index and
uses that result for drawing, hit tests and button commands. An invalid
draft retains first-group assignment so it can still be edited (S12).
Tools preview drawing and hit testing also share SceneLogic's scroll
position transform. Disabling an axis suppresses any offset left on that
axis by earlier wheel input, including while editing the viewport.
Tools rechecks the shared sprite-sheet cache fingerprint after reading a
cached sheet or rasterizing a new one. A result from changed input bytes is
discarded, even if timestamps and file sizes match the starting snapshot (S25).
Widget raster dependencies are resolved before fingerprinting, while images
still decode on demand. The first decode of a standalone Widget image no
longer changes the dependency list or invalidates its own sprite sheet.
Tools includes the actual particle texture file in the Armature dependency
signature even when it was resolved through the emitter's textureFileName.
The same signature watches files that reached decoding but could not be
opened, and directories searched during Armature dependency resolution.
Adding or repairing a source invalidates the cached model and sprite sheet.
Client Scene preparation and geometry calls read sprite and window transforms
through the shared placement parser. Window sizing still consumes axis scale
before the shared placement matrix applies rotation and reflection (S05/S08).
Client Scene windows validate the source and slice together through the shared
window binding at preparation and use the same binding for the loaded texture.
Tools delegates numeric slice dimensions and scale limits to the Rust
window planner for both preview and save checks. Integral JSON floats
remain valid pixel counts in the authoring adapter (S08).
Tools authoring validation checks normal button scroll commands through
the same parser and atomic command evaluator as runtime, including buttons
owned by show events. Editor-specific field diagnostics remain in the host.
The common Gravity emitter can now sample directly from the visible interval
of an Armature track (S15). It preserves the start across visible display
changes, restarts after a hidden key, and produces no particles while hidden.
The same emitter settings parser accepts both the typed plist used by Client
and a decoded JSON dictionary for the Tools native bridge (S18). The
animation test compares the resulting matrix, color and blend in both
representations. The common raster request batches frames for a single
texture and applies owner tint in Rust. The test covers frame order,
visibility, restart after a hidden key, continued emission across a visible
display change, tint composition and empty Radius-mode output.
The consumer raster paths still need to invoke the emitter.
Tools `bcdaa11` delegates embedded particle plist classification to the
shared extractor instead of checking the emitter keys again in the native
bridge. The native bridge build, Clippy and 46 consumer-parity tests passed
with the current pin.
The shared blend validator checks the source and destination factors
independently. Gravity uses this validator and preserves Tools' truncation
of authored plist values. Wiring the same validator into the consumer
sprite adapters requires a newer SceneLogic pin (S18).
Tools' integer-frame motion preview and viewer diagnostics now share the
same native Armature pose adapter as Scene raster requests. GPU and CPU
preview paths receive the same evaluated transforms, tint and draw
properties. The diagnostics reuse the composed sprites for alignment.
Particle rendering still has host logic (S18).
Tools' Scene animation framing evaluates its sampled motion frames with
that same adapter before passing sprite quads to the shared bounds
calculator. The authoring camera preserves its existing sample selection
and padding (S18).
Tools' on-demand Armature poses and integer pose cache generation use
the native pose adapter. It preserves fractional sample positions, negative
preroll keys and discrete key selection while using the pinned integer-frame
API (S18).
The active Tools viewer has removed its separate Python Armature tween and
parent-transform evaluation. Python binds native draw records to the
decoded textures and retains particle rendering (S18).
Client's standalone Armature key sampler now uses the shared timeline
for transform and color interpolation. It retains authored fields from
the active key and matches the Client pose sampler at fractional frames (S18).

The consumer comparison in [test_report.md](test_report.md) verifies atlas
restoration and dependency lookup through the Client WASM and Tools native
entry points (S16 and S17). It also verifies single-hit pointer ownership and
activation (S13) and the pause and resume contract for animation clocks (S18)
through the Client and Tools WASM entry points.
The same suite compares full-image projection and hits under rotation, flips
and non-uniform scale at the logical Scene viewport size (S05/S06/S09).
Client now uses the shared viewport clip and rectangle containment for draw
and hit testing, with scroll clip bounds and edge hits compared against
the Tools WASM viewport (S09/S12).
Client also delegates conversion from the CSS clip to the WebGL scissor to
`Surface::scissor`. Its renderer tests cover fractional CSS dimensions and
skip drawing when the framebuffer has an empty axis (S09).
Client delegates sprite hit testing to `Placement::hit`, including inverse
projection and rejection of empty local bounds (S09).
Client also uses `Placement::draw_plan` for WebGL patch projection. Its
adapter supplies centered, Y-up geometry and passes UV metadata to the
shader for horizontally flipped and repeated patches (S07–S09).
The WASM comparison verifies SE gain and reservation capacity, including
idempotent release after the slot has been reused (S20).
Tools locates embedded preview children and their owner event positions in
Rust/WASM. The browser retains the original editor records and looks them up
by those positions. Rust/WASM also orders the root entries and preserves
registry order for unplaced draft entries. The editor enumerates its live
registry objects and retains their identity (S03).
Tools editor field validation now uses the shared `FontRef` and `Label`
through WASM. Tools document validation calls the same field validator via
the native bridge and retains its document limits and filesystem checks.
The Client Scene validator agrees on the tested field values (S19).
The Tools native bridge supplies the validated local font path, face index,
line spacing and RGBA to the Pillow adapter for measurement and drawing
(S19). Filesystem scope, symlink checks and font loading stay in the host.
The shared `TextPlacement::new` accepts measured raster dimensions and an
attachment offset directly. Tools already uses shared rectangular hit
containment. Adopting the placement constructor requires a newer pin (S19).
Tools resource validation also runs the shared button transition parser.
It reports Client compatibility warnings alongside missing-resource findings
and retains the editor's save-time name policy (S14).
Tools button preview checks the same binding through WASM before reporting
the transition request. Condition evaluation remains with the game (S14).
The consumer test verifies entry and visible model priorities against the
deduplicated Tools physical resource diagnostics for a shared-path fixture
with critical, prefetch and on-demand uses (S15).
The WASM comparison verifies exclusive toggles and the resulting visibility
of embedded children and show-existing targets. Tools also handles incomplete
exclusive-group drafts in its Rust adapter (S10/S11).
Client WASM and native Tools agree on repeat-button cap geometry and
three- and nine-slice patch geometry in the tested modes (S07/S08).
Tools Python validation and projection use the shared isometric model
through the native bridge. Tests compare the native and WASM outputs, and
verify that Client placement preserves saved pixel coordinates (S21).
The Tools inspector accepts only edits successfully projected by Rust/WASM.
Its native and WASM entry points use the same adapter for choosing forward
or inverse projection (S21).
Tools normalizes browser wheel input in Rust/WASM before applying shared
scroll bounds. Its editor-specific step size and axis policy remain as
documented in the specification differences (S12).
Tools preview applies normal-button scroll group commands through the shared
atomic command API. The WASM comparison covers valid and duplicate-target batches
with the same initial group visibility (S11/S12).
Tools selects the wheel target in Rust/WASM using shared viewport bounds.
The overlap test covers its last-visible policy and Client's unique-target
policy (S12).
Tools accumulates sprite and attached text corners in Rust/WASM and applies the
shared scroll clamp to those bounds (S12/S19).
Tools viewer, animation and viewer PNG export use shared atlas restoration
plans. The viewer computes plans in batches per atlas and keeps Pillow's
clockwise or counterclockwise pixel transpose in the adapter (S16).
The atlas consumer test verifies XML plist embedded bytes and the external
lookup tiers, including metadata names, basename and page groups (S16).
Client's WASM entry point sizes and frames browser-owned buffers through
SceneLogic. The adapter copies payloads directly between JavaScript buffers.
The browser-buffer and byte-slice entry points produce the same bytes in the
contract test (S25).
Tools viewer uses one bounded ExportJson read and the shared classification
for both direct Armature loads and family dispatch. The comparison checks
Client and Tools classification and ambiguous input rejection (S17).
Tools animation dialog frame stepping uses the same SceneLogic frame
selection as the preview. The checked `logical_frame` API is exposed for
Client clips with durations beyond u32. The shared timeline and pose APIs now also accept fractional and long frame positions directly. Consumer adoption requires a newer pin (S18).
Tools BGM picker and native preview request use the same SceneLogic
registration selection. Both entry points were compared with Client WASM
for automatic and explicit requests (S20).
The shared document edit can copy several root snapshots as one transaction.
It preserves their authored layer order, assigns an explicit name to each
copied descendant and remaps references among them. Tools clipboard wiring
requires the newer submodule pin (S22).
Tools routes BGM and SE registration renames and deletions through the
shared document edit endpoints. SceneLogic updates background button SE
references alongside asset references. Tools retains its draft edit path
for documents the shared edit cannot accept and for background SE edits
that the older submodule pin cannot complete (S22).
Tools checks the saved Scene name set for zero and colliding IDs before save.
Python supplies SHA-256 digests and SceneLogic interprets their u48 prefixes.
The save check retains the existing authoring name policy (S02).
Tools' Quest route preflight passes exact authored button names to the shared
control lookup. The native bridge now returns unique and ambiguous names
directly. Saved Scene traversal still uses the Python adapter (S24).
The Quest route reference check passes those names directly as well. The
shared lookup checks each name and QuestID, while the Python adapter retains
the original row ordering and diagnostic text (S24).
Tools generated-source migration delegates old PNG identity and UV eligibility
to SceneLogic. The Python host still decodes images, hashes RGBA bytes and
scans candidate files (S23).
The migration bridge also uses SceneLogic to choose a unique matching source
or validate an explicit choice against the measured candidate data (S23).
The migration planner submits those choices in bounded batches per scene.
Each reference keeps its own diagnostic and the original report ordering.
Candidate prescan uses the shared plist reader and passes the decoded
document to the viewer once a relevant frame is found. Scene sprite preview
and viewer export reuse the frame's batch-computed restoration plan (S16/S23).

| Scope | Current status |
|---|---|
| S01 | Client uses the shared Scene v2 envelope for serialization and deserialization. The shared parser supports duplicate-key rejection and the Client input size limit. Wire preparation assembles layout, transform matrices, slice windows, initial visibility, button transitions and resource planning. End-to-end consumer validation and remaining appearance fields are pending. |
| S02 | Client runtime and publication use shared Scene name validation and index construction with Client's SHA-256 adapter. Tools applies the same 120-character schema limit. Its integration branch passes precomputed digests to the shared index builder for duplicate names, zero IDs and ID collisions. Shared index JSON and qualified asset references are implemented. |
| S03 | Typed and wire Scene definitions share the layout that flattens nested show definitions, validates references and flags, and merges absolute child layers with root order. Client SceneView uses the wire layout for model ownership, embedded loading flags and draw order. Tools preview passes canonical asset references and owner relations into the same Scene layout builder. Its Rust/WASM adapter preserves editable fallback placement for invalid drafts. The Client and Tools WASM comparison covers nested absolute layer order, duplicate slots and duplicate canonical references. Tools registry traversal remains pending. |
| S04 | Logical paths, filename-only ASCII folding, direct images, plist sprite sources, and shared font path checks are implemented. Client dictionary compatibility and normal Scene material reads use the shared runtime path and filename key. Request lookup preserves directory case and rejects generated paths and reserved roots before checking the dictionary. Tools Scene preview uses the shared authoring path validator before resolving local files, retaining its accepted legacy path spelling. Scene save validation batches image and audio source paths through the same authoring validator and preserves their editor diagnostics. Wire decoding covers primary image, button and toggle sources, including UV and explicit atlas storage. Prepared Scene dependencies include typed image states, audio, animation and font references. Client animation preparation uses shared entry points for embedded particle declarations and the declared plist texture payload. Remaining nested appearance fields and Tools particle preview integration are pending. |
| S05 | Client uses shared Scene dimensions, affine placement, projection, inverse projection and safe-area viewport. Tools uses shared affine placement, projection and inverse projection for sprites, editor handles and hits. The editor composes its zoom and pan through the shared affine operations and uses the same matrix for drawing, pointer positions and scroll handle bounds. Zoom controls, fit and guides remain editor policy. |
| S06 | Client validates normalized UV rectangles and uses shared nearest-even crops for repeat buttons and slices. Tools uses the shared UV↔pixel conversion and ten-decimal serialization in both its WebView editing path and native image cropping. Both consumers enable round-trip JSON number decoding on the current submodule reference. A regression covers pixel 19 at a numeric UV immediately below the half-pixel boundary across image conversion, sliced windows, and repeat-button geometry. The WebView uses loaded dimensions for local numeric edits and shared affine projection for pointer and overlay coordinates. Both WASM adapters use the shared centered cover UVs for backgrounds. Synthetic normal-image tests confirm that fractional-edge size differences affect hit bounds. Verification against existing Scene assets remains pending. |
| S07 | Client uses the shared crop, cap, tile geometry and draw-only press transform. Tools uses the same geometry to validate and rasterize repeat-button patches and applies the shared press transform in WebView drawing. Client Scene loading and Tools runtime validation use shared appearance decoding for repeat and press-scale buttons, including independent plist caps. Tools passes authored UV crops directly to shared repeat-button geometry. Synthetic pixel sampling agrees with the Client shader coordinates for fractional crop edges, separate caps, and a partial final repeat. Real rendered pixel comparison is pending. |
| S08 | Client, the Tools native preview and the Tools WebView use the shared three- and nine-slice bounds and patch generation. The WebView uses Rust/WASM to validate edited dimensions before and after loading the source. It allocates the Canvas from the shared output extent and paints the shared patches. Tools retains its editor allocation limit and field diagnostics. Tools native preview and save validation pass the authored UV to the same geometry used by Client. Consumer tests compare cropped patch origins across the native and WebView adapters and check rejection when a crop leaves no center span. Cross-consumer rendered pixel comparison and a shared output limit policy are pending. |
| S09 | Client projects vertices and maps pointer hits through the shared viewport and affine transforms. The WebGL adapter batches button placements into one Rust hit query, preserving draw order and disabled physical hits. Tools preview uses the shared placement hit test with the Scene viewport, scroll clipping and scroll translation. Consumer tests compare hits on a translated sprite and surrounding clip edges. Shared prepared layers, visibility, scroll offsets and resolved geometry can produce ordered drawing and hit results. Client assembles the ordered runtime frame in one Rust request and submits validated geometry and draw properties to WebGL. Both consumers use shared placement and clipping, with synthetic comparisons for reflected sprites and clipped input. Live rendered pixel comparisons remain pending. |
| S10–S11 | Client uses shared exclusive toggle proposals and visibility closure, including embedded assets, shared targets, structural hide and scroll group overrides. Client stages a change before committing it so critical assets can be prepared first. Tools uses shared toggle proposals for independent and valid exclusive groups, and shared reachability for embedded children and show-existing links. The Tools Rust/WASM adapter resolves reference edges and scroll memberships in one request before applying the existing editor hide precedence and scroll group activation policy. Cross-consumer parity for those policies remains pending. |
| S12 | Client uses the shared scroll viewport, enabled axes, draw translation, unique wheel target, wheel displacement and atomic group commands. Tools uses the shared viewport for clipping and hit containment, and applies normalized wheel input and content clamping as one Rust operation. Its content bounds include attached text and embedded content. Client continues to accept explicit offsets without content clamping. Tools retains its existing wheel conversion and overlap priority. Cross-consumer policy comparison is pending. |
| S13 | Client and Tools preview use shared pointer ownership, cancellation and one-time release. Client pointer handling, control activation and button binding registration use the shared asset-reference parser. The adapters supply browser events, hit identity and layout validity. Tools retains frontmost hit selection and cancels a normal button on pointer exit. Client uses SceneLogic's `ActionTransition` for one-time Action delegation, completion and explicit permission for an authored JSON transition. The Client runtime owns the active business Action and dispatches it through its existing bindings. |
| S14 | Client Scene loading, startup reference checks and the WASM transition handler use the same Scene transition JSON parser as the Tools native validator and WebView preview. Client reference checks use the shared diagnostics for missing destinations and condition bindings, including embedded buttons. Client asynchronously evaluates only the next condition requested by the shared route resolver. The SceneLogic controller owns the active and pending Client tickets. The browser adapter checks the prepared Scene and current distribution identity before publishing, then confirms or cancels the shared ticket. Client uses the shared Action decision, with game-specific dispatch in the Client adapter. |
| S15 | Typed and wire Scene layouts feed the ticket-scoped load plan with deduplication, priority propagation and critical readiness. Wire extraction covers primary assets, repeat parts, separate edges, referenced SE, attached fonts and declared particle plists. The Tools Scene validation command uses the shared entry and initial-visible plans to report missing local files as game-readiness warnings. Client SceneView checks completion against the shared plan after entry preparation and before committing a toggle. Client animation preparation uses SceneLogic to validate particle declarations and extract the named field from plist files read through the asset resolver. Client binds per-view readiness planning to the runtime transition ticket before checking asset readiness. Stale and wrong-Scene tickets are rejected at the WASM boundary. Required visual and audio bindings report successfully read canonical files to the ticket-scoped plan, including files discovered during loading. Failed read attempts remain available for invalidation without being reported as ready. Client verifies gzip integrity for declared particle textures in Rust and uses Rust gzip decompression for embedded atlas bitmaps. Client and Tools bind decoded particle textures to draws generated by the shared Gravity sampler. Tools also checks inferred Armature atlas references in Scene load diagnostics. Full file-level scheduling before decode remains open. |
| S16 | Client Canvas restoration and Tools Scene/atlas previews use the shared plan for packed bounds, original size, trim and rotation. Both consumers use shared plist decoding, embedded atlas texture extraction and external texture candidate tiers. Both recognize atlas page groups as the final lookup tier and reject distinct matches within the first matching tier. Client resolves registered paths and Tools supports an explicitly selected file. SceneLogic exposes frame enumeration and trim geometry before image decoding, with a separate texture-bound check. Client binary and XML atlas loading now use shared frame enumeration, trim geometry and packed extents directly from the decoded plist values. Synthetic tests cover a rotated, trimmed frame and its texture extent. Client JSON atlas planning uses the same frame geometry and tests verify the result matches decoded plist frames. Geometry strings follow the shared decimal parser, which rejects empty components and hexadecimal literals. Tools batches frame geometry through the same parser for atlas viewing, missing-image previews and generated-source migration. Tools still enumerates permissive legacy page groups and preserves its frame names and warnings. Viewer export uses the same restoration adapter. Client consumes the shared Canvas matrix, and Tools consumes the shared inverse turn. Live browser/Pillow pixel comparison remains pending. |
| S18 | Client uses the shared Widget pose evaluator, Armature hierarchy and draw properties, affine and easing calculations, and per-asset Scene clock with continuing playback for hidden assets. Client uses the shared 60 Hz frame and completion calculation for looping and one-shot Armature playback. It passes authored key times directly to the shared pose evaluator for integer, fractional and long frame positions. The shared crate also implements pivoted quads, UV fractions and transformed bounds. Tools uses the shared frame evaluator, Armature hierarchy and Widget transforms, visibility and inherited opacity for individual raster requests and sprite sheets. Tools runs its preview clock and clip frame selection in WebView WASM. Both consumers suspend their shared clocks on document hide and exclude background time on return. Tools uses the shared timeline for negative-time Armature tracks. Both consumers use the shared Gravity evaluator for particle transforms, color and blend, and bind textures in their rendering adapters. The consumer test compares the resulting draw data, including display changes and reactivation. Browser pixel output remains unverified. Tools retains its editor playback controls and first-sheet readiness policy. |
| S19 | Scene JSON decodes attached labels into shared label and font-reference validation, measured raster bounds, and parent-relative placement. Client checks attached labels at Scene load, including embedded assets and disallowed owners. Tools uses shared pixel bounds and raster origins in font previews and document resource validation. Its WebView uses the shared TextPlacement for text drawing, selection extents, scroll bounds, and hit testing, with owner transforms supplied by the editor. The WASM test covers reflected attachment offsets and readable glyph orientation. Pillow still measures and rasterizes the explicitly selected project font. Font publication, common font engine selection, and Client rendering remain open. |
| S20 | Client uses shared automatic and named BGM selection and the owned audio controller for retain, start and permission-wait decisions. Client cancels superseded preparation and preserves the current track on a failed in-Scene switch. Client Web Audio and Tools WebView reserve, start and release SE through the owned audio controller. Tools WebView uses the shared BGM controller to decide whether to retain a playing track, reject superseded requests, and confirm a replacement after the new player starts. It clears stale playback identity if the browser has no live player. Both consumers apply shared percent-to-gain conversion. The Tools selector requires a choice when multiple tracks are registered. End-to-end playback parity remains pending. |
| S21 | Client and Tools use shared forward/inverse projection, snapping and position updates for Scene image isometric metadata. Tools uses the shared defaults and projection for placement, drag, keyboard movement, field edits, duplication and paste. Loaded px/py are preserved until explicitly edited. Rendering keeps the authored pixel coordinates. Comparison with existing scenes in a live WebView remains pending. |
| S22 | The Tools editor uses shared rename and deletion plans for collision checks, descendant removal and reference changes. It also uses shared exclusive-group transactions for explicit grouping, moves, and detachment with source-group default repair. Scroll group renames and deletions use the shared event reference rewrite for root and embedded assets. Root layer edits use shared layer classification to preserve nested embedded slots. Root duplication uses the shared offset and subtree transaction with editable child names. Image/button/toggle and image-to-slice conversion use shared edit transactions, including reference rewrites and child removal where applicable. The slice dialog takes its initial dimensions and borders from shared cropped-source geometry. The editor retains viewport limits, membership editing and Undo/Redo. Clipboard paste uses the shared snapshot copy transaction for root and embedded assets, preserving relative layers and rewriting internal targets. The editor validates that the destination and clipboard remain current before committing a single Undo/Redo edit. |
| S23 | Tools invokes the shared v1 upgrade and generated-source rewrite through a native bridge. The upgrade preserves implicit draw order. Tools uses shared traversal for all generated material references and for records eligible for rewriting. It preserves authored diagnostic order. The rewrite validates selected plist references and rejects generated references in unsupported fields before the Python adapter produces a write plan. The Tools v1 upgrade passes its 32 MiB Scene file limit to the shared parser. Generated-source rewrite uses the 32 MiB limit for the Scene and the shared JSON input limit for its separate replacement payload. Tools discovers files, decodes images and hashes RGBA locally with shared legacy hash headers. SceneLogic checks the decoded or filename identity, candidate selection and rewrites. The native integration test verifies idempotence. Pillow and filesystem write verification are pending. |
| S24 | Client resolves declared Actions through the shared wire control index, including root-only lookup, handler kind, availability, Scene scope and transition conflicts. Tools Quest route authoring and publication use the same index to enumerate root and embedded Scene definitions and check saved button names against known Quest IDs. Tools parses the saved Quest Scene through the shared v2 JSON pass-through at its existing file limit and rejects duplicate keys. The native route validator also rejects duplicate button rows. Tools still collects available Quest IDs and validates Quest contents. The shared index does not count show-existing events as extra definitions. |
| S25 | Client's byte-slice preimage path uses shared fingerprint framing, and Quest display-model checks use the shared model identity and Armature comparison. Tools uses the shared derived pose preimage for persistent sprite-sheet keys, hashing the animation source and referenced file contents and including the raster version, clip and frame range. The Tools adapter uses file content digests for in-memory model, bounds and sheet lookups and retains directory observations for resolution changes. Material revision comparison is implemented in SceneLogic. The WASM browser-buffer path uses the shared sizing and payload-framing API. SceneLogic exposes canonical bytes for parsed Scene documents. JSON whitespace and ordinary object key order do not affect those bytes. Authored layer order, scroll registry order and source changes affect the identity. Tools uses canonical serialization for derived pose settings. The existing Client model fingerprints and Tools source digests use raw input bytes. |
| S17 | Client WASM and the Tools native file reader parse ExportJson through the shared document API, reject duplicate keys, and use the shared structural check for an Armature array or Widget object. Client also validates Armature motion ownership through the shared index. Client and Tools use shared default Armature companion naming. Client uses scoped motion selection and atlas sprite resolution. Tools uses the shared sprite index to reject ambiguous Armature and Widget sprites. Tools Armature rendering respects display-level atlas references over texture-level references. Both consumers use the shared dependency catalog. Client retains an owned filename index between WASM calls and passes the relevant bucket to the shared catalog. Tools supplies candidates confined to the selected material root. The Tools Scene Widget raster loader also uses the common file reader and keeps its existing 12,000,000-byte limit. Consumer tests compare the file readers for both document families, UTF-8 BOM input and duplicate keys. Both consumers use shared keyframe order, duration, blend validation and parent-first pose evaluation. Their source adapters retain authored diagnostic fields and viewer-specific input allowances. |

Client and Tools each record the same `SceneLogic` submodule revision, `8a83a18`, in their committed Git trees. Consumer setup is documented in both repositories. The shared parity harness covers the implemented contracts listed in the [test report](test_report.md). See also the [architecture overview](architecture.md), [Scene contract](scene_contract.md), [API reference](api_reference.md) and [migration record](migration.md).

The updated consumer references make the newer APIs available. Ordinary
image UV rounding (S06), slice output limits (S08), and the
wheel policy for overlapping scroll groups (S12) still need a decision.
Attached-text publication remains reserved by UI-35 (S19). The browser pixel
comparison uses standard-library `unittest` and requires Playwright and
Chromium. Tools Scene animation startup and raster checks also run directly
under `unittest`; the raster checks require Pillow.

Client native tests and the wasm32-unknown-unknown compile check pass. The Tools bridge builds and a sample v1 migration preserves registry order in `asset_order`. Local Git operations inside the installed submodules are blocked by Git's ownership check.

A command-line Cargo override verified both current consumers against
SceneLogic `ebc2798`. Client native Scene tests, both WASM builds, the Tools
native bridge, and 125 Node animation, runtime and parity tests passed.
Updating and validating the committed submodule references remains pending.

Tools Scene diagnostics now follow ExportJson references into plist files and
report which plist has a missing texture. Tools particle preview, dependency
inspection and Scene diagnostics use the same SceneLogic authoring path check
for `textureFileName`. The filesystem adapter verifies that the resolved file
stays under the plist directory. Client particle rendering remains pending.

The shared Gravity sampler now excludes emission midpoints after the authored
duration, including when the duration falls inside an emission interval. The
Tools preview applies the same boundary while its shared sampler integration
is pending.

Client particle preflight resolves `textureFileName` relative to the canonical
plist path returned by installed asset storage. Its diagnostics identify the
authored plist reference when no installed path can be resolved.

Tools preview, resource diagnostics and migration now consume the plist kind
from the native decoder. Particle classification uses the same SceneLogic
extractor as Client, so a partial emitter or an atlas with emitter keys cannot
be treated as a particle by only one Tools entry point.

Tools save validation obtains scroll membership references and button events
from the shared Scene layout when it can build that layout. For invalid drafts,
the editor retains its existing traversal to display individual event errors.

The Tools preview clock uses shared logical-frame sampling for elapsed 60 Hz
ticks and keeps the editor's fractional seek position as an offset. The
consumer test covers both sides of a tick after a fractional seek.

Tools uses the shared revision comparison when finalizing animation bounds
and cached models, as well as when publishing raster sheets. A metadata-only
change to a file preserves its revision. Resolved content changes and search
directory changes still invalidate the result.

The Tools pointer adapter validates button and toggle references with the
shared AssetRef parser before capturing a press, alongside the Client's
existing checks. The owned-reference input API is still awaiting pin adoption.

When a Scene load-plan retry reports a different dependency set, SceneLogic
recomputes inherited priority and removes orphaned files. Dependencies that
are still reachable through another binding keep that binding's priority.

Client preparation records invalidations of already-read files used by a
pending Scene. Such a preparation fails before it can replace the active
Scene, and the failure includes the invalidated file and binding reference.

Client checks the active Quest route dictionary against the loaded
`quest_select` document on entry. The runtime and Tools use the same control
index and exact-name lookup to reject missing and ambiguous button bindings.

The shared control index now uses the AssetRef name rule. Root and embedded
controls with names that cannot be addressed by layout or input are rejected
before Action and Quest route resolution.

Native transition tickets now retain their issuing controller identity. Two
controllers loading the same Scene and distribution with identical request
numbers cannot accept or cancel each other's tickets.

Client echoes the requested condition when submitting an asynchronous Scene
route result. The shared route evaluator also accepts a name-checked response.
A result for another condition leaves the current request pending.

Client's atlas page fallback now follows the shared frame-shape test for
scalar coordinates. A page containing a sprite named `x` remains a texture
candidate. The shared frame parser with the corresponding rule is pending
adoption through the updated submodule pin.

Atlas restoration exposes an exact affine transform from the packed rectangle
to its upright output, including clipping and both quarter-turn directions.
The current Client Canvas and Tools raster adapters still apply the rotation
from their pinned restoration results.

Shared scroll input converts deltas only on enabled axes. Overflow on an
enabled axis rejects the operation, while a finite delta on a disabled axis
cannot block movement on the enabled axis.

Client BGM playback also checks that its prepared resource still belongs to
the current Scene audio binding when a decode is replaced. The previous track
remains selected when a pending replacement is invalidated.

Client separates required load-plan bindings and the selected BGM from
prefetch-only bindings when a file changes during Scene preparation. A stale
prefetch is discarded and can be loaded again without rejecting the transition.

Client validates reported physical readiness files with the shared runtime
dictionary path predicate before completing required load-plan resources.

Shared Armature sampling returns the selected key unchanged at and before
its timestamp. Pre-roll and repeated timestamps therefore keep their authored
pose without evaluating interpolation at a zero-length progress boundary.

The Tools Armature raster bridge observes the same key boundary using its
current pin. Shared consumer coverage checks a negative-zero input frame
through the native bridge, alongside fractional and repeated timestamps.

Client now uses an upper-bound search in normalized Armature tracks. This
matches the shared Timeline and Tools sampling strategy without scanning all
earlier keys on each drawn frame.

Tools previews a particle emitter as Gravity only when its decoded mode is
exactly zero, as in the shared sampler. Fractional and unrecognized mode
values do not enter the Gravity renderer.

Tools asset diagnostics reuse each resolved file's structural check for the
duration of a single load-plan inspection, including plists shared by multiple
ExportJson files. Diagnostics still identify the individual Scene bindings.

Tools Armature preview passes explicitly referenced particle plists to the
shared dependency resolver even when `config_file_path` omits them. Render
bindings use the authored reference, so two resolved emitters with the same
filename in different folders retain separate bindings.

Tools Scene diagnostics also inspect particle display declarations that are
absent from `config_file_path`. The preview follows Client's convention of
using the display name as the plist reference when `plist` is absent.

The shared ExportJson dependency catalog also provides a distinct list of
particle display references. It preserves the first occurrence and reports
missing configured paths without folding them into the atlas list. Adapters
can use this list after updating the shared submodule reference.

Tools Scene diagnostics now validate XML and binary atlas frame geometry with
the same shared parser as Client and report the failing frame name. The
editor's permissive file inspection still supports malformed draft atlases.

Client schedules required Scene visuals and audio before optional prefetch.
Rust returns a single ordered list for the browser to start, and the existing
Scene invalidation test verifies that a required visual starts before an
optional visual registered earlier. The release WASM build, WASM Clippy and
126 combined Scene, animation and consumer parity tests passed on
`codex_alpha_version` (`02a233af`). The same change is included in the
Client integration branch (`7af0fa24`).

The Client and Tools integration branches also build together with the
SceneLogic source at `e8ca378`. The combined main tests and the particle
parity suite passed against the rebuilt binaries. See [the test
report](test_report.md) for revisions and build configuration.

### S15 Client declared-file ordering

Client derives its preparation order from the shared declared-file plan
(`cd52cd64`). File reads that become runnable together are submitted in plan
order (`de1c294d`), while each consumer still holds its own storage lock and reports its
own verification and readiness. Required preparation still precedes optional
prefetch. A model can discover additional reads during decoding, so the
startup queue cannot schedule those files up front. All 268 Client JavaScript
tests passed with the built WASM core, including the file-order regression.

Toggle activation also uses the shared declared-file plan for critical assets
that become visible (`828c8638`). Their existing per-model preparation runs
concurrently, and the toggle commits only after the required bindings are ready.
The four native Scene View tests and 69 WASM Scene runtime tests passed.

Files discovered during Client decoding inherit their binding's required
priority as soon as a read becomes runnable (`c734d2f5`). The runtime
regression verifies that a newly resolved required texture starts before a
declared optional texture when both enter the queue together. All 69 WASM
Scene runtime tests passed.

Client atlas decode errors include the dictionary-resolved external texture
path (`f4d72e58`, S16). The animation tests cover both the critical preflight
and the sprite decode failure against the same binary plist fixture. All 13
animation tests passed.

Tools uses the same Rust draft-link traversal in native widget diagnostics
as in the WebView (`c386813`, S03). The Python adapter preserves the existing
diagnostic paths and traversal order. A native bridge smoke test checked
nested events and invalid child groups. The browser-backed Python suite
requires the local pytest and Pillow environment.

Prepared Scene frames reapply the destination scroll group's enabled axes
before composing a saved offset into drawing and hit testing (S09/S12).
A regression passes an offset from a differently configured group into a
clip-only group and compares both draw and hit outputs. All 31 document,
drawing and scroll tests passed.

The Client View and Tools preview WASM parity test now passes a nonzero
offset on both axes into a vertical-only group. It compares the clipped
placement and checks points on and beyond the shifted sprite edges (S09/S12).
All 56 consumer parity tests passed.

Tools checks that a dependency is unchanged while hashing its contents
before it uses the digest as an animation cache identity (`f35055b`, S25).
A Python smoke test changed a synthetic file while hashing and verified that
the read was rejected and a fresh read produced the new digest. The Pillow
and pytest integration test remains unverified on this machine.

Tools preview detaches browser audio sources after playback ends or fails
(`2b7366f`, S20). The adapter test covers a playing BGM alongside five
simultaneous effects, recovery of a slot after failure, and rejection of a
late duplicate completion. All 41 preview tests passed.

Tools Armature drawing passes authored tracks directly to the shared
fractional pose sampler (`5b50a70`, S17/S18). The bridge builds each
track once per batch and no longer reconstructs an interpolation segment
for each frame. The existing parity cases for preroll, duplicate key times,
fractional frames, tint and particles passed in the 56-test suite.

The Tools Widget adapter prepares scene geometry once per native batch
(`9c1a397`, S17). It samples the shared preview tracks at each requested
frame and passes the sampled state to the shared pose planner. The Widget
batch regression and all 56 consumer parity tests passed.

The Tools native Widget bridge applies defaults, detects authored fields
and decodes visibility before sampling shared preview tracks (`a1fb66d`).
Python retains legacy scalar conversion at the input boundary. The parity
fixture checks duplicate key times, an invalid numeric field's default,
and recovery from a hidden key. All 56 parity tests passed.

Tools button appearance and UV validation also reuse the shared embedded
widget traversal (`49e64a0`, S03/S07). The adapter chooses authored sibling
order for the existing button diagnostics. A Python bridge smoke test verified
nested button references and ordering.

Client uses the shared Scene envelope validation before resolving external
Action and Quest route bindings (`7b11b025`, S01/S24). Client and Tools
now both reject a v1 Quest selection document at the binding entry point.
The Client Scene and consumer parity suites passed 125 tests together.

Client also uses the shared envelope and condition-name contracts when
checking transition destinations (`21d9367b`, S14). The route check rejects
unsupported Scene versions and malformed condition registries before
reporting missing destinations or conditions. All ten native Scene runtime
tests passed.

Client Scene View initialization, critical bindings and file scheduling
use the shared envelope validation (`1a1adeff`, S01). The startup and
binding entry points reject unsupported versions and invalid Scene names.
File scheduling also checks that the document matches the preparation
ticket's Scene. Five native Scene View tests and 82 WASM Scene and
animation tests passed.
