# Test report

## Shared crate

The native suite covers projection and clipping,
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

Client `8fb9e6c3` and Tools `f7aedcc` were rebuilt with the SceneLogic source
from parity revision `5f5a142` using a Cargo override. Its Rust sources match
`640aa5a`. The Client release WASM, the Tools native bridge and Tools preview
WASM built successfully. All 129 Client Scene runtime, animation and updated
consumer parity tests passed, including the cross-consumer particle draws.
All 42 Tools Node tests passed. The shared native suite, Clippy, formatting
and release WASM build passed.

The broader Client Node run initially found three fixture failures on both
branches. The fixtures now model OPFS presence with a missing legacy build
directory, an active Service Worker controlling the page, and a document
that accepts the foreground listener. All 313 Client and parity tests passed
with the normal Client build (`f7c5af6d`, `bf94bbb9`) and all 314 passed with
the integration build (`2aec3f97`, `ea5d3db2`). The difference is one Scene
runtime test on the integration branch. Actual browser startup is a separate
check.

A separate checkout for testing real submodule pins could not be provisioned.
Git stopped at the first local clone because the SceneLogic Git directory is
owned by a different account from the sandbox process. Neither consumer was
checked out for this test. The staged SceneLogic entries in the original
Client and Tools repositories still point to `043e8c8`.

Regression `b423324` on `codex_tools_particle_parity` ran against Client
`58ab8b9c` and Tools `aeab09e` with the SceneLogic source at `18645b2`.
It compared native and WASM particle matrices, RGBA and blend factors for six
frames, including Radius mode and a return from an out-of-range display key.
The 49 shared parity tests and 78 Client animation and Scene runtime tests
passed. The consumer builds used a local Cargo override for validation. The
normal submodule references and real browser or WebView rendering still
need verification.

The integration branches were rebuilt with Client `7af0fa24`, Tools
`16729ff` and a build-time Cargo override to SceneLogic `e8ca378`. The Client
release WASM, Tools native bridge and Tools release preview WASM builds passed.
The 127 combined tests from the main parity suite and Client Scene runtime and
animation suites passed. The 49-test parity suite at `b423324`, which includes
the native/WASM particle draw comparison, also passed against these binaries.

The audit at SceneLogic `8d750b8` passed the full native Rust suite,
all-target Clippy, format checking and the release WASM build. Client
`43c1387a` passed its 16 Scene runtime, Scene view and static-source tests
and WASM check. Tools `0372d45` passed native Cargo tests, release preview
WASM build, native Clippy and formatting. The consumer commands ran against
their installed `043e8c8` code. Both HEAD trees still lack a committed
SceneLogic gitlink. The index links and newer shared crate build therefore
provide separate evidence, and the final same-revision build remains open.

### Same-revision build from committed sources

Client `7b78eb15` and Tools `4ad3820` were built in isolated source
directories, each using its own copy of SceneLogic `d5f7a6b` at the
submodule path. Client also used its recorded GameLogic `3187ae2`.
The Client contract WASM build and its 10 native library tests passed.
The Tools native bridge and preview WASM release builds passed.
The combined contract, Client Scene runtime and Tools Node suites passed
all 145 tests. The worktrees' staged SceneLogic gitlinks remain at
`043e8c8`. This check validates source compatibility with `d5f7a6b`.
Submodule initialization from the remote, live WebView behavior and
real-device rendering still require separate verification.

Client's full native suite passed after switching Scene geometry, index and
route handling to the pinned shared crate (`f607ff1`). The same revision passed
the Client WASM compile check and native Clippy.

After the Client input, toggle and BGM integrations, the WASM contract build
and all 255 Node tests in the Client test script passed. These exercise the
browser adapters in the Node harness; device and WebView checks remain separate.

After the Armature hierarchy integration, the Client WASM contract suite
passed all 261 Node tests and its standalone replay checks. A subsequent
contract rebuild passed the 122-test run covering Client Scene runtime,
audio, animation, and the cross-consumer comparisons. The Client WASM
Clippy run passed after flattening the reported Quest resume branch.
The Client native Scene input tests now exercise qualified button and toggle
references. The focused native run across Quest storage and Scene geometry,
input, runtime and view passed all 31 tests.
SceneLogic's native suite, all-target Clippy and formatting checks passed.
The Tools preview WASM release build, WASM Clippy and formatting checks passed.

The Tools Python migration entry point invoked the shared Rust bridge in a
local smoke test, preserving the implicit draw order and existing v1 fields.
The smoke test also covered invalid input and a repeated call on the v2
result. The installed Python 3.9 does not include pytest, so the Tools pytest
suite and browser tests remain unverified in this environment.

The Tools Python bridge was also exercised with all four repeat-button cap
modes and an invalid width. A test ZIP included the release bridge, and Python
successfully used the extracted executable to plan a repeat button. These
checks verify the patch plan and bundle entry point. The Pillow pixel suite
still needs to run.

The Tools window bridge was exercised for nine-slice and both three-slice
directions. The checks covered source crops, destination rectangles, repeat
and stretch flags, nearest-even output rounding, and source and output limits.

The packaged Tools UV bridge passed 100 seeded round trips against Python's
previous ten-decimal conversion. Additional checks covered exact nearest-even
half-ties and a normalized interval that collapses to zero pixel width.

The Tools rename bridge was checked for exact typed references, repeated uses,
nested-name collisions, and missing sources. The editor's Node tests checked
that the returned reference positions update root and embedded events, order,
loading and scroll membership while preserving the source document.

The Tools deletion bridge was checked for nested removal, duplicate draft
names and invalid owners. The editor test also verifies surviving references,
reindexed child layers and that planning leaves the source document untouched.

The Tools Node grouping tests invoke the native bridge. They cover explicit
configuration, moves, group repair in registry order, untouched draft data,
invalid selections and preview reset behavior across Undo/Redo snapshots.

The Tools scroll-group edit test runs the native bridge and checks rename and
deletion of matching root and embedded events while preserving unrelated events.

Client and Tools agreed on output size, source crop and placement for synthetic
unrotated and clockwise-packed atlas frames using their actual WASM/native
entry points. Client's Node test also checks the Canvas calls and rejects an
out-of-bounds crop before allocating a canvas. Tools Pillow pixel execution was
unavailable in this environment.
The native batch restoration check verifies that invalid frames produce
individual diagnostics and that full-frame crop geometry stays the same for
both packed rotation directions.

The reproducible consumer comparison uses the Client WASM bindings and the
Tools native bridge from sibling checkouts. Run `npm run pretest` in Client
and build both Tools bridges in Tools, then run the comparison in SceneLogic.

```sh
# Tools
cargo build --offline --locked --bin scene-tools-bridge
cargo build --offline --locked --release --target wasm32-unknown-unknown --bin scene-preview-clock

# SceneLogic
node --test tests/consumer-parity.mjs
```

All twenty-eight tests passed on Windows. They compare atlas restoration and bounds
rejection, animation dependency resolution, single-hit pointer input (S13) and
animation timing (S18).
The pointer test covers ownership, activation once, busy state, expired layout,
release outside the hit and explicit cancellation. Overlapping hits and
browser event handling are outside this comparison.
The animation test checks the first sample, the Tools 60 Hz tick boundary,
background pause, foreground resume and repeated visibility notifications.
It exercises the clocks through WASM without rendering.
The background test (S06) compares source pixel crops at the Scene aspect
ratio and on both sides of it, and checks rejection of an empty texture.
The transformed image test (S05/S06/S09) compares Client draw vertices with
Tools canvas coordinates at equal viewport scale, and checks interior and
exterior hits after rotation, non-uniform scaling and flips on each axis.
The scroll clip test (S09/S12) compares the viewport rectangle and hits at
and just outside its edges. It also verifies that Client suppresses hits
when a scroll clip lies entirely outside the viewport.
The layer order test (S03) compares the Client Scene view's order with the
Tools WASM layer merger for nested toggle children and duplicate layer slots.
Tools receives the same fixture's event tree and derives the owner indices
through its preview WASM API before assigning layer slots.
The duplicate-slot case also checks that the Tools draft entry point produces
an editable order while the strict validator continues to reject the layout.
The audio test (S20) compares linear gain and the five-slot SE limit. It
checks that releasing a reservation permits another effect and that a delayed
duplicate release does not free its replacement.
The attached text test (S19) compares the Client Scene validator with the
Tools native and WASM validators for Unicode text, offsets, font size, font
references and RGBA. It does not require a font file or a rasterizer.
The transition test (S14) checks a valid route, a destination exceeding the
Client name limit, and duplicate conditions. Tools continues to return the
resource plan alongside the transition compatibility issue. The Tools
preview WASM binding is checked against the same cases.
The load-plan comparison (S15) checks Client entry and visible model
priorities against the Tools native resource diagnostics for a common fixture.
Tools reports a shared file once at the higher priority, retains both model
references, and excludes an on-demand child of an OFF toggle.
The required file paths from the Tools result are also fed into Client's
readiness report. Client waits for the missing visible binding and reports
ready once both required bindings have resolved, with prefetch still absent.
The toggle test (S10/S11) checks initial selection, repeated selection and
switching between two exclusive members. It compares the reflected state and
visibility of both a referenced root and an embedded child. An independent
toggle hides the referenced root while its show request remains active, then
restores it when switched off. It also covers the Tools draft fallback for
incomplete exclusive groups.
The repeat-button test (S07) compares cap selection, horizontal mirroring,
crop bounds and center span in all four edge modes. The slice test (S08)
compares output extent, source crop and repetition in nine-slice, horizontal
and vertical modes under non-uniform scale with repeat and stretch fills.
The slice test compares the native Tools bridge, the Tools WebView WASM bridge,
and Client WASM. It checks the Tools draft extent, source bounds, destination
rectangles, repeat tile sizes, and rejection when a source or output is too
small. It does not compare pixels painted by the browser.
The isometric test (S21) compares native and WASM projection, inverse
projection and snap behavior in Tools. It verifies that Client placement uses
the authored pixel position even when the isometric metadata differs.
The Tools wheel test covers pixel, line and page units, axis selection,
invalid deltas, the step limit and clamping against measured content (S12).
The clamp input is accumulated from canvas-space content corners in Tools
WASM. The Tools editor suite also checks attached text in those bounds.
The command-batch test compares group visibility changes and rejection of
duplicate targets through the Client and Tools WASM adapters (S11/S12).
The overlapping-viewport test checks the shared hit bounds and documents the
different target policies: Tools selects the last visible authored group,
while Client requires exactly one visible group at the pointer (S12).
The atlas source test compares embedded XML plist bytes and external lookup
tiers through the Client WASM and Tools native entry points. Both prioritize
the real metadata name, the fallback metadata name, matching basename and
page group in that order (S16).
The structure fingerprint test compares both Client WASM preimage entry
points for multibyte labels, a typed-array slice and an empty payload.
Input order matters, and both paths reject duplicate labels, missing payloads
and an empty adapter name (S25).
The ExportJson comparison confirms Armature and Widget classification, and
rejection of ambiguous and unsupported shapes (S17).
The playback boundary test compares the Client's sampled Armature pose with
the frame selected by the Tools preview and frame controls, including loop
wrap and a finite clip's final held frame (S18).
The BGM test compares automatic selection for zero, one and multiple tracks,
as well as explicit valid and unknown names, through Client WASM and both
Tools adapters (S20). It also compares retaining an identical content hash and
replacing a changed hash through Client WASM and the Tools native bridge.
The Client check changes the mixer volume before evaluating retention.
The Client Web Audio suite also switches Scene while SE decoders are opening.
Late decoder completion closes the old handle without scheduling PCM or
releasing any of the five new Scene reservations.
The Tools save-time SceneID test checks the big-endian SHA-256 prefix and
injects zero and colliding IDs through the native bridge (S02).
The native Quest button classifier test covers exact case, Unicode, embedded
newlines, duplicated names and blank-key rejection (S24).
The same contract test exercises exact route keys and reports both ambiguous
button and missing QuestID diagnostics when a row has both issues.
The generated-source test checks that a missing decoded PNG requires a
legacy content-addressed filename and full UV, while decoded pixels allow
UVs that round to the full bitmap. Partial crops are rejected (S23).
The migration candidate check also covers unique, ambiguous, explicitly
selected and mismatched candidates through the native bridge.

The Client route adapter test runs each condition evaluation in its own WASM
object. It covers requesting conditions in route order, rejecting duplicate
submissions, stopping at the first true result and returning no destination
when all conditions are false.

End-to-end Client/Tools parity for drawing, input, playback and the remaining
shared contracts still needs verification.

At SceneLogic `e1cef36`, `cargo test --offline --locked --all-targets` passed
95 tests on Windows. The WASM target check, Clippy with warnings denied, and
`cargo fmt --check` passed at the same revision. This checks the standalone
crate. The Client and Tools gitlinks still point to `043e8c8`.

On Windows, `cargo test --offline --locked --all-targets` passed 139 tests
against the Client working tree at `39dce625`, including the existing local
changes and the staged `043e8c8` SceneLogic gitlink. This run verifies the
current consumer tree and pin. A run against the newer shared crate remains
required after both consumers update their submodules.

The Windows Node run against the current Tools working tree and shared
comparison suite passed all 67 tests. The full Client Node suite passed 257
of 261 tests. Four failures remain in fixed Build cache projection, missing
fixed Build dictionary handling, incomplete GameAssets startup, and offline
economy initialization. All four also fail when the two test files run in
isolated copies of committed Client web sources at `cda1ccd3` and at the
parent of `6cafd9b0`, using the same currently built contract WASM for both.
This rules out the coalesced pointer JavaScript change as the cause. It does
not establish the first failing Rust revision.

After updating the Client test fixtures for OPFS fallback, active Build
identity, incomplete publication diagnostics and committed economy recovery,
all 261 Client Node tests passed on Windows at `a2bc6cfb`. The tests still
exercise the missing-manifest and missing-dictionary failures, prevent
adoption of incomplete publication, and check retry and loss of the
authoritative economy record.

Native Tools WebView and decoded atlas pixels were not verified. The Python
environment lacks pywebview, Playwright, Pillow and pytest.

An isolated copy of committed Tools `6473260` with SceneLogic `04b488f` in
its local `SceneLogic` directory passed `cargo check --offline --locked
--all-targets` and the release build for `scene-preview-clock` on
`wasm32-unknown-unknown`. This verifies that the existing Tools Rust sources
compile against the newer crate before wiring newer APIs into the adapters.
The live Tools submodule still points to `043e8c8`.

An isolated Client `986904a6` copy with SceneLogic `43f8029` and the Client's
GameLogic `3187ae2` passed native library checking, contract WASM compilation
and Node bindings generation. GameLogic's tracked Quest fixture was included
for the contract build. The test runner summary was lost to a console encoding
error on the first run. A paired rerun used the same SceneLogic `43f8029`
under both Client `986904a6` and Tools `6473260`, with the generated Node
bindings marked CommonJS. The Client Scene runtime and shared comparison
suites passed all 100 tests in the isolated environment. Both live SceneLogic
submodules remain at `043e8c8`.

Both current consumer working trees were checked against SceneLogic `ebc2798`
using Cargo's command-line `paths` override. `cargo tree` confirmed that both
resolved the standalone checkout. Client passed the WASM library check, the
release WASM build, and all 16 native tests in `scene_runtime`, `scene_view`,
and `static_sources`. Tools passed the bin check and built the native Scene
bridge and release WASM preview clock. After regenerating Client's Node
bindings, the Client animation and Scene runtime suites and shared consumer
parity suite passed all 125 tests. The standalone SceneLogic Rust suite also
passed. The override applies only to these commands. Both staged gitlinks
remain at `043e8c8`; these results verify compatibility with the newer crate
but do not verify a fresh submodule checkout.

Client and Tools integration builds against SceneLogic `62cc80a` passed
320 Client Node and parity tests and 46 Tools Node tests. Client
`6ec0e32a` subsequently passed all 139 native Rust tests and Clippy against
SceneLogic `540f5f4`. Both build sequences used local Cargo overrides.

The Gravity particle comparison from the dedicated parity branch now runs
in the main consumer suite. All 54 tests passed with the locally built
Client WASM, Tools native bridge and Tools preview WASM. The particle
fixture compares geometry, tint, blend factors and visibility transitions.
Live browser and Pillow pixel output were outside this run.

## Standalone and pinned consumer checks

- SceneLogic `47112dd` passed all 112 native Rust tests, rustfmt, Clippy
  with warnings denied, and the `wasm32-unknown-unknown` library build.
- Tools `49e64a0` passed rustfmt, native Clippy, the release WASM preview
  build, and all 56 Node preview tests.
- Client passed its native Rust suite. The Client `be4c06ec` WASM build
  and Clippy passed. The Scene, animation and consumer parity suites
  passed 138 tests together. Client rustfmt reported differences in
  unrelated Quest and storage code.
- The Client and Tools gitlinks both pointed to `2056ddc` during those
  consumer runs. A temporary Cargo path override resolved SceneLogic
  `47112dd` for both consumers. Client WASM and both Tools targets passed
  `cargo check` against that local source. The committed pins were unchanged.

The next run built the Client WASM, Tools native bridge and Tools release
preview WASM against standalone SceneLogic `fc130ab` using the temporary
Cargo path override. All 138 Scene runtime, animation and consumer parity
tests passed against those binaries. The Client build included unrelated
worktree edits in the Quest code, so this run is not a clean-checkout test.
The recorded submodule pins were unchanged.

## Browser slice sampling

`python -B tests/test_slice_browser_parity.py -v` runs the standard-library
`unittest` suite and builds the checked-out
Client and Tools WASM adapters offline and uses Playwright Chromium to compare
their actual WebGL and Canvas pixel reads. Set `TEST_CHROMIUM_PATH` to an
installed Chromium executable to use it with Playwright. The fixture checks
fixed borders and interior linear interpolation on synthetic horizontal and
vertical slices without installed game assets. Python and JavaScript syntax checks passed. The
browser cases are skipped when Playwright or Chromium is unavailable.
Both cases share one isolated build of each WASM adapter. The test runner
removes its temporary Cargo target directories at teardown, including after
a failed test or build. The regular Client and Tools targets are untouched.

From the Tools repository, `python -B -m unittest discover -s tests -p
test_scene_animation_startup.py -v` runs the Scene animation regression
suite without pytest. Material lookup only requires the Rust bridge. The
raster cases require Pillow, and the browser startup case also requires
Playwright and Chromium.

## Standalone and consumer regression suites

At `fa123be`, all 114 standalone Rust tests passed with `cargo test --offline
--locked --all-targets`. Clippy and formatting also passed. The Node consumer
harness passed 59 tests using the available Client WASM and Tools adapter
artifacts. This run did not use rebuilt consumers at the latest standalone
SceneLogic source revision.

To select separately built artifacts for `tests/consumer-parity.mjs`, set
`SCENE_CLIENT_WASM_JS` to the absolute path of the Node-target wasm-bindgen
module, `SCENE_TOOLS_PREVIEW_WASM` to the preview WASM file, and
`SCENE_TOOLS_BRIDGE` to the native executable. Unset variables use the usual
sibling repository build outputs.

For a Node-target wasm-bindgen output under a directory marked `type: module`,
use a `.cjs` extension for the generated JavaScript file. Keep the adjacent
WASM file name unchanged. Use a dedicated Cargo target directory for the
Client parity build when other Client work is active and remove that
temporary directory after verification.

All 59 cases also passed with freshly built Client WASM, Tools preview WASM,
and the Tools native bridge using standalone SceneLogic `8346bf4`. Cargo's
temporary path override emitted a warning for the changed `serde_json`
feature set. The checked-in submodule references were unchanged.

The Tools Python adapter was also exercised against the native bridge using
temporary synthetic material files. It resolved mixed-case PNG and HCA
filenames, rejected a mismatched directory spelling, and returned a separate
result for a font path. The resolved HCA reached the existing decoder consent
check without invoking a decoder. All 59 Node consumer cases passed with the
updated Tools bridge.

At `d7409ee`, the load-plan, document, atlas, and UV suites passed all 38
Rust tests. Both WASM adapters and the native bridge were rebuilt against
that standalone checkout, and all 59 Node consumer comparisons passed.
The Client build used an isolated target with development debug symbols and
incremental output disabled after an initial disk-space failure. The Client
and Tools Git references stayed at `2056ddc`.
