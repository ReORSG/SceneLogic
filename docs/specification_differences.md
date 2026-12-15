# Specification differences

## S06 UV and texture geometry

Tools restores integer pixel edges using nearest-even rounding. Client uses
that rule for sliced windows and repeat buttons. Its usual image geometry
uses the continuous normalized span to obtain the displayed size. SceneLogic
now exposes both operations explicitly. Pixel-authored UV uses ten decimal
places and the left/top-inclusive, right/bottom-exclusive pixel rectangle.

Consumer integration must compare actual dimensions and hit geometry before
changing the default operation for ordinary images. The common unit tests
cover nearest-even ties, collapsed bounds, authored round trips, and
background cover. No cross-consumer comparison has run yet.

## S08 Slice output bounds

The current Tools and Client apply different resource ceilings to the scaled
output. The geometry core takes explicit side and pixel ceilings while
consumer fixtures and the common publication limit are being verified.
The 8192-pixel base-side limit, nearest-even output dimensions, and
one-pixel minimum center match the current Scene window contract.

## S11 Initial scroll group visibility

For a group referenced only by a normal button's show or toggle command,
Client starts visible and the Tools preview starts hidden. The Scene schema
defines the precedence of a confirmed button command and the opening of
groups controlled by toggles. The initial state of this button-only case needs
a decision before replacing the Tools preview policy.

The Client contract explicitly uses reachability from the initial roots and
groups. The Tools preview currently starts with every group enabled, which
can retain a cycle without any external trigger.
