# Specification differences

## S02 Scene name length

The current Scene JSON schema sets `sceneName.maxLength` to 120 for a Scene
and its transition destinations. The 12 Scene filenames in the checked-out
GameAssets tree were at most 12 characters long. Tools now applies the 120
ASCII character limit to save, rename and destination checks. Its native
SceneID validation uses the same `SceneName::new` as Client publication and
runtime. Tools retains the Windows reserved filenames check at its file
boundary.

## S06 UV and texture geometry

Tools restores integer pixel edges using nearest-even rounding. Client uses
that rule for sliced windows and repeat buttons. Its usual image geometry
uses the continuous normalized span to obtain the displayed size. SceneLogic
now exposes both operations explicitly. Pixel-authored UV uses ten decimal
places and the left/top-inclusive, right/bottom-exclusive pixel rectangle.

Consumer integration must compare actual dimensions and hit geometry before
changing the default operation for ordinary images. The synthetic
cross-consumer test uses a 10×8 texture. UV boundaries authored from integer
pixels yield the same dimensions within floating-point precision. The
fractional UV `[0.25, 0.1875, 0.85, 0.8125]` yields 6×5 in Client and 6×4 in
Tools. For a sprite centered in the scene at unit scale, Client hits at a
vertical distance of 2.25 pixels from the center and Tools misses. Both miss at
3 pixels and hit at the center. Using the pixel-authored UV makes the Client
and Tools hits agree for these points. Existing Scene assets still need to be
compared before selecting a rounding rule for ordinary images.

## S08 Slice output bounds

The current Tools and Client apply different resource ceilings to the scaled
output. The geometry core takes explicit side and pixel ceilings while
consumer fixtures and the common publication limit are being verified.
The 8192-pixel base-side limit, nearest-even output dimensions, and
one-pixel minimum center match the current Scene window contract.

## S08/S09 Slice sampling

Client's WebGL textures use linear filtering. Tools uses nearest sampling
when it constructs slice rasters in Canvas and Pillow. A scaled patch can
therefore use the same source rectangle and yield different pixel values.
The current specifications do not select a common sampler. The patch
comparison remains verified, and the sampling decision is pending.

## S11 Initial scroll group visibility

For a group referenced only by a normal button's show or toggle command,
Client starts visible and the Tools preview starts hidden. The Scene schema
defines the precedence of a confirmed button command and the opening of
groups controlled by toggles. The initial state of this button-only case needs
a decision before replacing the Tools preview policy.

Validated Tools preview graphs now use the Client reachability rule from
SceneLogic. A cycle of toggle-controlled groups stays closed without a
reachable trigger. Invalid editor drafts still use the existing fallback.

The consumer parity test covers a group controlled by both a toggle and
ordinary buttons. Both consumers keep a confirmed hide through toggle
changes, and keep a subsequent confirmed show after the toggle turns off.

## S15/S20 Background button effects

Tools authoring supports an effect attached to the background button. The
editor inspection load plan follows that effect from `background.main` and
reports an unresolved registration without discarding the image dependency.
The closed Client background schema has no nested button field. Runtime load
planning and the Client's title-specific action retain their current scope.

## S19 Attached text publication

The current Scene schema's UI-35 boundary reserves attached-text publication
until the label structure, redistributable project font identity and delivery,
and common glyph handling are specified. Editor text measurements and shared
placement tests do not establish a Client publication contract. Client drawing
and font distribution remain pending that contract.

## S25 Particle structure and raster cache identities

The Client ExportJson adapter uses `client.exportjson.v2` for models that
reference particle plists. Its inputs are the original ExportJson bytes,
atlas definitions in the established order, then particle plist bytes in
first display-reference order. Alias references to the same installed plist
use one input. Embedded texture bytes are part of the plist input. External
textures are verified separately. Models without particle inputs still use
`client.exportjson.v1`. Tools includes external image content in its sprite
sheet cache key because that key identifies rendered pixels.
