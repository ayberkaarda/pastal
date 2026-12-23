# DXF patterns

PASTAL reads ASCII DXF files that follow the AAMA (ANSI/AAMA-292) or ASTM D6673 conventions.

**Source.** The standard itself was not bought. The layer map follows two public descriptions that agree with each other: *ePattern ASTM Standard* by DH Patterns and Fit, and the format notes of the Patro project. The reader was tested with synthetic files only. No file from a real pattern program has been read yet.

## Structure

- One `BLOCK` is one piece in one size. Blocks inside blocks are refused, as in the standard.
- Texts outside the blocks describe the whole style: `Style Name`, `Sample Size`, `Author`, `Units`, `Grade Rule Table`.
- Texts on layer 1 inside a block describe the piece: `Piece Name`, `Size`, `Quantity`, `Material`. All other texts are kept as notes.
- `Quantity: 1,2` means one piece as drawn and two mirrored ones. `Quantity: 3` means three as drawn.

## Layers

| Layer | Meaning | Use |
|---|---|---|
| 1 | Cut line, texts | One closed line, from any number of parts |
| 2, 3 | Turn and curve points | Not needed: the cut line already has the shape |
| 4 | Slit and V notches | Depth in z, width as thickness, direction as angle; or a line of two points |
| 5 | Grade references | Not used; other sizes are read from their own blocks |
| 6 | Mirror line | The half piece is completed. Marks with the text `NM` are not repeated |
| 7 | Grain line | The piece is turned so that this line runs along the fabric |
| 8 | Internal lines | Kept as marks |
| 9, 10 | Stripe and check references | Points and lines are kept |
| 11 | Internal cutouts | Kept as lines; the fabric inside is not used for other pieces |
| 13 | Drill holes | Points or circles |
| 14 | Sew lines | Kept as lines |
| 15 | Annotation | Kept as notes |
| 80–83 | T, castle, check and U notches | As layer 4 |
| 84–87 | Copies for quality checks | Not needed |
| any other | — | Reported |

## Elements

`LINE`, `POLYLINE` and `LWPOLYLINE` with arcs, `ARC`, `CIRCLE`, `ELLIPSE`, `SPLINE` with control points, `POINT`, `TEXT`, `MTEXT`. Curves become segments that are at most 0.05 mm away from the curve. Any other element is reported.

## Units

The unit comes from the text `Units` and from `$INSUNITS`. The program asks the user if

- neither is there,
- they disagree, or
- the largest piece would be shorter than 100 mm or longer than 10 m.

The question shows the size of the largest piece in millimetres for each unit. `$MEASUREMENT` is not used, because it only selects line patterns.

## Repairs

Two repairs are made, and each one is listed: gaps up to 0.5 mm in the cut line are closed, and repeated points are removed. Everything else is left to the pattern maker: a crossing cut line, a larger gap or a second contour makes the piece unusable, and the report says why.

A missing grain line is not repaired. The x axis is used, and the user has to confirm it.

## Text encoding

UTF-8 first, then the code page that the file names. If it names none, Turkish Windows (1254) is assumed and reported.

## Limits

64 MiB, one million elements, four million points, 20,000 points per cut line, 5,000 parts per piece.

## Known gaps

- Rule tables (`.rul`) are not read. A file that refers to one is reported.
- The instructions `Rotation`, `Flip`, `Tilt` and `Fold` are shown as notes. The user sets these rules in the program.
- Binary DXF, and splines that have only fit points.
