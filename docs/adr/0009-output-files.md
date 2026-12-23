# 9. Show and save the same file

Date: 2026-12-23

## Status

Accepted

## Context

A marker that is printed in the wrong size, or that differs from the preview,
costs a whole stack of cloth. Drawing the preview from the internal data and
writing the file by other code would leave room for such a difference.

## Decision

- Only a `ValidMarker` can be turned into a `Drawing`, and only a `Drawing` can
  be printed. The type system keeps invalid markers away from the paper.
- The program first makes the complete file and keeps it in memory. The preview
  is read back from these bytes: PDF pages with `hayro`, a PDF reader that
  shares no drawing code with the writer `krilla`; plotter files with a small
  reader of our own. Saving writes the same bytes.
- Before saving, the marker is validated again and compared with the one in the
  file. If it was moved in the meantime, nothing is written.
- Tests measure the finished PDF file: the square is 100 mm wide and pieces
  have their size and place.
- The program saves files and does not print itself. Printer drivers scale
  silently, and a program cannot see it. The first page therefore has a square
  that the user measures.
- Plotter files are HP-GL/2 with 40 units per millimetre. Texts use the letters
  of the plotter, which are ASCII, so Turkish letters lose their marks there.
- The interface writes the texts of the report, because it knows the language
  and the number format. The numbers come from Rust, and Rust refuses the report
  of a plan with invalid markers.

## Consequences

- A preview needs the time to make the whole file.
- `hayro` adds a PDF renderer to the program (Apache-2.0 or MIT).
- The scale of the paper still has to be checked by hand once per printer.
