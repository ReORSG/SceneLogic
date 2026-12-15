# Scene contract

The runtime preparation entry point accepts version 2 and a validated Scene
name. The index maps names to nonzero 48-bit IDs derived from the first six
bytes of SHA-256. The digest is supplied by the caller. Asset references keep
the complete name after the category prefix, including embedded dots.

Root visual assets appear once in asset order. Embedded show definitions have
an owner and an absolute layer. Background and audio are excluded from visual
order. Root critical and prefetch lists address root assets; embedded loading
flags belong to their owning show definition.

Positions use a centered 1280 by 720 Scene, with positive X rightward and
positive Y upward. UV uses a top-left origin. Geometry can use either the
continuous extent or restored integral pixel edges while compatibility is
being checked. The draw path applies the viewport projection and scroll
clip; hit testing uses its inverse and the idle placement matrix.

Logical resource paths begin with ./assets/. Directory case remains
significant, and the filename alone is ASCII case-insensitive for matching.
Authoring and runtime retain separate format capabilities. A plist sprite
explicitly records its original plist and frame names.

This document describes the implemented typed boundary. Whole-document JSON
parsing and serialization, authoring draft support, and complete model
normalization are still pending.
