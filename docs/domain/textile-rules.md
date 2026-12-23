# Rules of the cloth

Every rule is a hard condition. The solver only tries positions that follow it, and the validator checks the result again on its own.

## Nap

| Setting | Directions |
|---|---|
| None | with the grain, both ways |
| One way | every piece faces the same way |
| Per garment | the pieces of one garment face the same way, garments may differ |

A piece may also be allowed across the grain, for example a facing. That needs cloth without a one-way nap. A small tilt can be allowed per piece.

Per garment, the search never turns a single piece. When it is stuck it turns a whole garment, each piece in its place.

## Left and right pieces, and spreading

The size ratio counts garments per ply when all plies face up, and garments per **two** plies when they lie face to face.

| | Face up | Face to face |
|---|---|---|
| One left and one right front per garment | two placed pieces, one of them mirrored | one placed piece |
| Two identical collars per garment, the same as their mirror image | two placed pieces | one placed piece |
| One back per garment, the same as its mirror image | one placed piece | one placed piece for two garments, so an even number of garments is needed |
| One pocket per garment, not the same as its mirror image | one placed piece | refused: half of the pockets would come out wrong |

A piece also counts as its own mirror image if both match after a half turn, unless the cloth has a nap. Tubular cloth always lies face to face.

When the plies are turned over, the cloth has to keep its lengthwise direction if it has a nap. The program cannot check how the cloth is laid on the table.

## Stripes and checks

A matched piece has a reference point. Its position within the pattern repeat is either fixed, or the same for all pieces of a group within one garment. The repeat along the cloth and the one across it are independent, so lengthwise stripes, crosswise stripes and checks are the same rule.

The search chooses positions on the lattice of the repeat. Pieces that share a place in the pattern choose it together: from time to time they all move by the same amount, in steps of about 1 mm.

If the plies lie face to face, every second ply is mirrored. Whether its stripes still meet the pieces depends on how the cloth was laid. The marker is right for the plies that face up.

## Shrinkage

The piece is enlarged before nesting: length by `1 / (1 - s_length)` and width by `1 / (1 - s_width)`. Length means along the grain line of the piece, not along the screen, so a piece that lies across the cloth is still right after the wash. Notches, drill holes, inner lines and matching points move with the outline.

## Flaws

A flaw is a zone with a quality. A piece with a higher minimum quality stays out of it, other pieces may lie on it.
