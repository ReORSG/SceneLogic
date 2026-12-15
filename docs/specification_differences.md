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
