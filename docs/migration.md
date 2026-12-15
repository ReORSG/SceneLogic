# Migration

The target repository URL is the standalone repository's existing origin,
git@github.com:ReORSG/SceneLogic.git. Client and Tools should record the same
commit as a mode-160000 gitlink and initialize that recorded revision. Consumer
code should resolve the crate from its own submodule directory. Updating the
shared implementation requires making the new commit available first, then
moving both gitlinks to that revision and running their compatibility tests.

## Current integration state

Local cloning into Client/SceneLogic and Tools/SceneLogic failed Git's
ownership check. Both repositories currently have no SceneLogic gitlink.
No consumer path dependency or remote push is in place. The existing
implementations continue to own their respective runtime and editor entry
points.

The first consumer comparison should use the same authored Scene, resource
metadata, input sequence, and timestamps. Compare normalized references,
draw order, matrices, UV and hit results, then compare load and activation
decisions before removing the old implementations. See
[specification differences](specification_differences.md) for compatibility
decisions that remain open.
