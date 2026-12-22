# API reference

| Module | Entry points |
|---|---|
| document | SceneDocument::parse reads the v2 wire format. SceneDocument::prepare validates and prepares its layout, matrices, initial visibility, transitions and dependencies. PreparedDocument::load_plan produces a ticket-scoped plan. |
| scene, layout | Scene::prepare validates a typed definition. SceneLayout::build merges root order and absolute child layers. Prepared::controls and Prepared::load_plan expose indexes from the prepared Scene. |
| index, edit | SceneIndex::build and verify use an injected SHA-256 function. SceneIndex::from_digests applies the same index rules to precomputed SHA-256 digests. AssetRef::parse preserves qualified references. Document::rename and delete return edited copies. |
| asset, text, migration | AssetPath::new validates original logical paths. Label::new validates attached text. Raster::from_measured_bounds consumes font engine metrics. SceneHeader::upgrade and choose_source handle typed migration inputs. |
| geometry, uv, drawing | Affine and Viewport project points. UvRect converts image coordinates. Placement produces drawing quads, scissor, and hit results. |
| button, window | ButtonGeometry::compose and Window::geometry produce source and output patches. pressed_transform applies a draw-only scale. |
| visibility, scroll, input | Graph::visibility resolves show, hide, and scroll groups. apply_group_commands applies a validated batch. Input tracks pointer ownership and release. |
| transition, loading, bindings | Transition resolves destinations with caller-supplied conditions and identifies back requests. Controller issues owned tickets so request buffers may be dropped before async completion. Its ticket exposes the serial, Scene name and distribution identity to adapters. SceneHistory stores Scene names only. Controller commits ordinary, back and history-replacing requests after preparation succeeds. Plan tracks dependency readiness and retains its own ticket. Controls validates action and external mappings. |
| plist | `parse` decodes XML or binary bytes, `kind` classifies atlas and particle roots, and `binary` and `xml_tree` remain available for existing adapters. |
| atlas, export, animation, widget | frame_geometry reads atlas frames before the texture is decoded. FrameGeometry::bind checks the actual texture bounds, and Frame::restore computes rotated and trimmed atlas copies. Catalog and MotionIndex resolve parsed ExportJson references. animation::pose and widget::pose compute normalized poses. |
| audio, fingerprint, isometric | `Audio` selects playback intents from borrowed identifiers. `OwnedAudio` selects the same intents and retains owned identifiers through pending playback requests. `Token` exposes the generation and sequence for adapter handles. `write_structure` emits Client-compatible fingerprint framing. Isometric converts authoring coordinates in either direction. |

`SceneDocument::insert_root` adds a registration and its loading flags
in one edit. Visual roots append to `asset_order`. Embedded records
supplied with the new root keep their explicit layers, which must be
valid in the resulting Scene layout.

`SceneDocument::diagnostic_load_plan` returns the resources it can
identify and a list of dependency issues. Editors can report a valid
image dependency even when, for example, a BGM is incompatible. Use
`SceneDocument::load_plan` for transition readiness.

Use `Plan::discover` when parsing an atlas or animation reveals dependencies
before preparation finishes. The plan adds the files with the parent's
priority and marks the parent pending. Use `Plan::finish` to report the
preparation outcome, or `Plan::complete` when both results arrive together.
Each update must carry the plan's transition ticket.

`SceneDocument::declared_dictionary_paths` enumerates authored file and
plist references for dictionary compatibility checks. It walks root and
embedded assets, includes all declared button states and repeat parts,
and preserves the original spelling and invalid paths for diagnostics.

`document::embedded_particle_plists` validates the declared paths on an
animation asset and preserves their order. `atlas::particle_texture` reads the
declared texture bytes from a parsed particle plist. Texture decompression and
particle drawing are separate from these checks.

`SceneFrame::draw_with_labels` takes the same draw inputs as `draw`, plus
resolved label textures indexed by owner and authored label position.
Unready slots can be left empty. Ready labels share their owner's scissor
and are drawn after its visual patches.
`SceneFrame::draw_with_resources` additionally accepts animation parts in
evaluated order with their owner-local transforms. `FrameAnimationPart::new`
validates normalized tint and blend factors. Each planned quad carries those
values for the renderer, with the owner's transform and scroll clip applied.
`FrameAnimationPart::from_particle` binds a particle to a centered texture,
preserves its blend factors and composes its tint with the sampled bone tint.
`FrameAnimationPart::from_particle_display` samples an Armature draw and
binds the live particles to a resolved texture in emission order.

`animation::particle::GravityEmitter` parses Gravity and Radius settings from a
particle plist. `sample_visible` uses the authored display timeline to
identify the current emission interval. Sampling returns one transform,
RGBA tint and blend pair per live particle. The caller supplies the decoded
texture dimensions and owner transform and draws the resulting commands.
`ArmatureDraw::particles` uses the interval attached to a sampled particle
display, so hosts can pass the resolved emitter and texture size directly.
The particle uses the bone transform before sprite skin is applied.
`raster_samples_json` batches up to twelve frames for one texture and bone
display track. It derives emission time from the authored display keys and
composes each particle tint with the sampled owner tint. Radius emitters
interpolate the orbit radius and advance the orbit angle independently of
sprite rotation. Unknown modes produce empty frame results.
`animation::blend_factors` validates integer source and destination factors
for both sprites and particles. The particle plist adapter retains the
legacy preview's numeric truncation before validation.
Use `SpriteGeometry::pixel_to_world` to project source texture pixels
through the sprite's UV crop, pivot and transform. It accepts horizontal
and vertical UV reflections while keeping camera and screen projection
in the calling adapter.
Use `ContentBounds` to combine unclipped, transformed sprite or text
rectangles. Pass its result to `ScrollViewport::offset_limits` or `clamp`
after selecting the content to include.

`Label::raster_key` identifies a raster by its text, font reference, size
and decoded RGBA. Use it to deduplicate labels before reserving pixels in
`RasterBudget`. Attachment offsets do not change the raster. A cache
that spans asset revisions also needs the font content identity.

Use `FrameGeometry::from_plist_record` when the caller already knows the
sprite name, such as in a batch that preserves the editor's frame labels.
It validates the same packed rectangle, trim and source size as atlas-wide
enumeration. Call `bind` once the backing texture dimensions are known.

`ButtonVisual::select` takes the pressed state and the validated optional
press scale. Select the pressed image for `PressedImage` and the idle image
for `Idle` or `ScaledIdle`. Use `draw_transform` for vertices and keep the
idle transform and bounds for hit tests.

`animation::sample_frame` returns the selected frame and whether the clock
reached the end of the first cycle. Use `completed_first_cycle` with the
authored loop flag to distinguish finishing a one-shot from completing a
loop. `frame_at` remains available to callers that need only an integer frame.

`RasterBudget::reserve` adds the measured area of one distinct text raster to
the Scene total. Callers deduplicate rasters by appearance before reserving.
An unsuccessful reservation leaves the total intact. `TextPlacement::new`
places the measured raster in its owner's coordinate system and preserves
glyph orientation under owner reflection.

The interfaces consume typed data and finite geometry values at their
documented validation boundaries. Use `plist::parse(&bytes)` for a complete
plist and `export::ExportDocument::parse(&bytes, max_bytes)` for ExportJson.
The host supplies bytes and enforces its file-read limits. The binary and XML
tree adapters remain available for existing consumers.
