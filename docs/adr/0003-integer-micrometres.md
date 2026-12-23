# 0003: Integer micrometres at every boundary

Status: accepted, 2026-12-23

## Context

Pattern files, storage, the interface and the plotter use different units. Repeated conversion of floating-point values changes shapes a little each time and makes comparison unreliable.

## Decision

A length outside the solver is an `i64` number of micrometres. Floating point is used only inside the solver and for intermediate results within a geometric operation. The result is rounded once, when it leaves.

## Consequences

- Equality, hashing and storage are exact.
- One micrometre is far below the validator's default tolerance of 100 µm, so rounding cannot make a valid marker invalid by itself.
- Rounding a simplified outline may cut into the original. Code that must only grow a shape has to round outwards, and a property test proves it.
