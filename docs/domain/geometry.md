# Geometry and the validator

## Coordinates

The fabric lies along x. `x` runs with the warp and measures marker length, `y` runs across the usable width. A piece is stored with its grain line along x. All coordinates are whole micrometres, up to one kilometre.

A pose is applied in a fixed order: mirror about the grain line, rotate about the origin of the piece, move. Quarter turns are exact. Other angles round once.

## What a valid marker is

| Rule | Measured how |
|---|---|
| Every required copy is there exactly once, nothing else | by number |
| Left and right pieces | the mirrored flag against the order; free when the cloth is spread face to face |
| Direction | allowed quarter turns, with an optional tilt |
| One garment, one direction | nearest quarter turn within the garment |
| Inside the fabric | exact bounding box |
| No overlap | shared area of the original outlines, see below |
| Knife gap | shortest distance between the outlines |
| Stripes and checks | position of the matching point within the pattern repeat |
| Flaws | shared area with a zone of too low quality |

One tolerance applies to every length measurement. The default is 0.1 mm.

**Overlap.** Two pieces overlap if the area they share is wider than the tolerance at its widest place. The shared area is shrunk by half the tolerance; what is left was too wide. A long strip of 0.05 mm is accepted, a strip of 0.11 mm is not. A very sharp tip can therefore reach further than 0.1 mm into another piece as long as the tip itself is narrower than that.

## Two sides that share nothing

The solver works on simplified outlines with fast tests. The validator uses the original outlines, exact integer tests and polygon intersection from `geo`. It never calls the solver, and only the validator can create a `ValidMarker`, the one type that exporters accept.

## Simplification

The solver may see a slightly larger piece, never a smaller one. Two steps are used: filling a dent, and extending two edges until they meet. A step is refused if it would touch another part of the outline. Every point of the result stays within the given tolerance of the original.

The solver then moves the sides inwards by up to 0.02 mm. Its collision engine treats touching sides as a collision, and without this step pieces that exactly fill the width would not fit. The amount is far below the tolerance of the validator, which still judges the original outlines.
