# 0002: jagua-rs as the collision engine

Status: accepted, 2026-12-23

## Context

Fast collision detection for irregular shapes is a solved but large problem. jagua-rs provides it, including discrete rotations, quality zones and a separation distance.

## Decision

Use jagua-rs 2.0.0 from crates.io, unmodified, behind an adapter in `pastal-solver`. No other crate may use its types. `sparrow` is only a benchmark reference; none of its code is used.

`geo` stays on 0.33.1, the version jagua-rs depends on. `deny.toml` refuses 0.34 and later, because two copies of the geometry types would not be compatible.

## Consequences

- jagua-rs is licensed under MPL-2.0. Using it unmodified in a larger work is allowed, and its source and licence are named in the third-party notices. If one of its files were ever changed, that file would have to stay available under MPL-2.0. We extend it from outside instead.
- An upgrade of jagua-rs and of `geo` is one change, not two.
- The validator in `pastal-geom` shares no code with this engine, so an error in one is visible in the other.
