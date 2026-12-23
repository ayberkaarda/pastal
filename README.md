<div align="center">

# PASTAL

**An offline desktop program for garment workshops: it reads pattern files, plans the cut, nests the pieces on the cloth with little waste, and prints the marker at full size. No marker leaves the program unless an independent validator has accepted it.**

English | [Türkçe](README.tr.md)

[![CI](https://github.com/ayberkaarda/pastal/actions/workflows/ci.yml/badge.svg)](https://github.com/ayberkaarda/pastal/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/ayberkaarda/pastal)](https://github.com/ayberkaarda/pastal/releases/latest)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

<img src="docs/images/app/en/05-search.png" alt="PASTAL searching for a shorter marker: 48 pieces in the sizes M, L and XXL on 146 cm wide cloth, 89.2 % efficiency, 3.32 m long, a yellow band that shows 16.5 cm saved since the start, and a chart of the length over time" width="900">

</div>

> **Version 1.0.0.** Everything below is in place, with an installer for Windows. Three things have not been tried in the real world yet: pattern files of a real customer (the test files are synthetic), a real plotter, and a printed page. See [Known limitations](#known-limitations).

**Worth a look:**

- **The search does not grade its own work.** The solver works on simplified outlines in floating point. The validator uses the original outlines in whole micrometres and exact integer tests, and shares no code with the solver. Only the validator can create a `ValidMarker`, and that is the only type that the printing code accepts, so an unchecked marker cannot be exported by mistake: it does not compile ([Geometry and the validator](docs/domain/geometry.md)).
- **The preview is the file.** The PDF or HPGL file is made first; what you see is read back from its bytes, and exactly these bytes are saved. If the marker changes in between, the old file is refused ([ADR-0009](docs/adr/0009-output-files.md)).
- **Nothing in a pattern file disappears silently.** An existing DXF library dropped damaged lines without a message, so the reader was written here. Every repair and assumption is listed, and what the file leaves open is asked: unit, grain line, quantity, gaps, unknown layers ([ADR-0006](docs/adr/0006-own-dxf-reader.md), [DXF patterns](docs/formats/dxf.md)).
- **Compared with a published solver, including the losses.** With the same number of threads and 10 s per run, the median length is shorter than that of [sparrow](https://github.com/JeroenGar/sparrow) on nine of twelve public instances and longer on three ([Benchmarks](#benchmarks)).
- **Plans on real lengths, honest about proof.** Every length in a finished plan comes from a marker that was really nested, not from an estimate. Small orders are solved exactly; larger ones use a search, and the screen says whether the plan is proven ([ADR-0007](docs/adr/0007-cut-planning-search.md)).
- **Same input, same marker.** With a budget of moves, a run on the same platform depends only on input, seed and version, not on the number of threads or their speed. Searches limited by time say that they cannot be repeated ([ADR-0004](docs/adr/0004-determinism.md)).
- **Killed in the middle of work.** A test kills the process while it edits a marker and checks that the next start offers the saved state, whole and not half written.
- **No network at all.** No account, telemetry or update check. The content security policy names only the program itself, the page cannot read or write files, and tests fail if this changes ([ADR-0005](docs/adr/0005-desktop-only.md)).

## Demo

<img src="docs/images/app/demo.webp" alt="Recording of PASTAL: a pattern file is opened, quantities are entered, a plan with three lays is made, the search shortens the first marker from 3.56 m to 3.46 m, a dragged piece turns red because it overlaps, the move is undone, and the marker is split into sheets" width="900">

Recorded from the real interface with the real commands behind it, in a headless browser. The wait for the plan, 10.5 s in this run, is shortened to about 2 s; everything else runs at its own speed.

## Features

- **Pattern import.** AAMA and ASTM files (DXF, ASCII) with all sizes, notches, drill holes, inner lines, half pieces that are mirrored, and Turkish code pages. One question at a time for what is missing.
- **Cloth.** Usable width, nap, stripes and checks with their repeat, shrinkage, flaws, face-up, face-to-face and tubular spreading, and the gap that the knife needs.
- **Rules per piece.** Grain direction, crosswise laying, a limit for the tilt, matching to the pattern, whether a flaw matters.
- **Cut planning.** Sizes and colours as a table or pasted from a spreadsheet; limits for table length, plies and garments per marker; up to three plans to compare.
- **Nesting.** A search that can be stopped at any time and keeps the best marker, on all processor cores.
- **Editing.** Drag, turn, slide until contact, lock, undo, and search again around locked pieces, with mouse or keyboard. Every move is checked against all rules, and the violation is shown with its size.
- **Printing.** A4 and A3 sheets with overlap and corner marks, PDF for wide printers, HPGL for plotters with pen, speed, origin and frames. The first PDF page is a 100 mm square to measure.
- **Cloth report.** Metres by colour and lay, cloth per garment and waste, as PDF and CSV.
- **Turkish and English**, both complete, usable with the keyboard, checked with axe in the browser tests.

Non-goals: pattern drafting and grading, cutter control, a web version, and anything that needs an account.

## Architecture

```mermaid
flowchart LR
  UI["Interface<br/>Svelte + TypeScript"]
  subgraph App["Desktop program (Tauri)"]
    CMD["Commands and events<br/>app/src-tauri"]
    PRJ["The open order<br/>pastal-project"]
  end
  IO["Files<br/>pastal-io"]
  PLAN["Cut planner<br/>pastal-planner"]
  SOLVE["Nesting search<br/>pastal-solver + jagua-rs"]
  VAL{{"Validator<br/>pastal-geom"}}
  DB[("SQLite<br/>pastal-store")]
  OUT["PDF, HPGL, CSV"]

  UI <-- "commands, events" --> CMD --> PRJ
  IO -- "DXF" --> PRJ
  PRJ --> PLAN
  PRJ --> SOLVE
  PLAN -. "lengths of real markers" .-> SOLVE
  SOLVE -- "candidate" --> VAL
  PRJ -- "every edit" --> VAL
  VAL -- "ValidMarker" --> OUT
  PRJ <--> DB
```

The interface contains no business rules: every change returns the whole order or the whole marker. The core works without a window, which is how most of it is tested ([ADR-0008](docs/adr/0008-work-without-a-window.md)).

**Critical path: search, check, edit, print**

```mermaid
sequenceDiagram
  participant U as Interface
  participant S as Search
  participant V as Validator
  participant F as File writer
  U->>S: start, with a time limit
  loop until stopped or out of time
    S-->>U: shorter marker found (preview)
  end
  U->>S: stop
  S->>V: best marker
  V-->>U: valid marker, or an error
  U->>V: move a piece
  V-->>U: violations with their size
  U->>F: make the file
  V->>F: ValidMarker
  F-->>U: pages, drawn from the finished file
```

Lengths are `i64` micrometres everywhere outside the search ([ADR-0003](docs/adr/0003-integer-micrometres.md)). All commands and events are listed in [docs/architecture.md](docs/architecture.md).

## Screenshots

Taken from the real interface in a headless browser, with a synthetic shirt in five sizes. Piece names come from the pattern file and stay as they are.

### A question instead of a guess

The file has no grain line for this piece. The dashed line shows what the answer means.

![Question about the grain line of a pocket with three answers](docs/images/app/en/01-question.png)

### Patterns

All pieces with their sizes, quantities and rules, and what was read, repaired or left out.

![List of eight patterns in five sizes](docs/images/app/en/02-patterns.png)

### Cloth

Nap, checks with their repeat, and a flaw that no piece may touch.

![Checked cloth with one-way nap and a marked flaw](docs/images/app/en/03-cloth.png)

### Cut plan

615 garments in three colours, cut in five lays, next to a plan with less cloth and one more lay.

![Cut plan with five lays and two alternatives](docs/images/app/en/04-plan.png)

### Editing by hand

A sleeve tilted by 5° breaks the grain rule and overlaps its neighbours. The marker cannot be printed like this.

![Marker with a red piece and five violations](docs/images/app/en/06-edit.png)

### Printing

The marker on A3 sheets, one sheet as it is in the file, and the square to measure.

![Marker split into 32 A3 sheets](docs/images/app/en/07-print.png)

### Plotter

The lines are read back from the HPGL file.

![Plotter drawing with a close-up](docs/images/app/en/08-plotter.png)

### Cloth report

How much cloth the order needs and where it goes.

![Report with 700 m of cloth by colour and by lay](docs/images/app/en/09-report.png)

## Tech stack

| Component | Path | Stack |
|---|---|---|
| Geometry and validator | [`crates/pastal-geom`](crates/pastal-geom) | Rust 2024, integer arithmetic, `geo` for polygon intersection |
| Nesting | [`crates/pastal-solver`](crates/pastal-solver) | Own guided local search on the collision engine `jagua-rs`, `rayon` |
| Planning | [`crates/pastal-planner`](crates/pastal-planner) | `microlp` for exact plans, simulated annealing for large orders |
| Files | [`crates/pastal-io`](crates/pastal-io) | Own DXF reader and HPGL writer, `krilla` for PDF, `hayro` to draw the preview |
| Storage | [`crates/pastal-store`](crates/pastal-store) | SQLite, one file per order |
| Desktop shell | [`app/src-tauri`](app/src-tauri) | Tauri 2, WebView2 |
| Interface | [`app/src`](app/src) | Svelte 5, SvelteKit, TypeScript, Tailwind CSS, Canvas 2D; types generated from Rust with `ts-rs` |
| Tests | | `proptest`, `insta`, `criterion`, `cargo-fuzz`, Vitest, Playwright, axe |

## Quick start

**Use it.** Download `PASTAL_1.0.0_x64-setup.exe` from the [releases](https://github.com/ayberkaarda/pastal/releases/latest). It installs for the current user without administrator rights. The installer is not signed, so Windows warns about an unknown publisher; compare it with `SHA256SUMS.txt`:

```powershell
Get-FileHash .\PASTAL_1.0.0_x64-setup.exe
```

To try it without your own patterns, open [`fixtures/dxf/shirt-five-sizes.dxf`](fixtures/dxf/shirt-five-sizes.dxf). The [user guide](docs/guide/kullanim-kilavuzu.md) is in Turkish.

**Build it.** Requirements: Rust (`rustup` installs the pinned version), Node.js 26.15.1, pnpm 12.30.1, `just`, `cargo-deny` 0.22.3, and Windows with WebView2 or Linux with the packages Tauri needs.

```sh
git clone https://github.com/ayberkaarda/pastal.git
cd pastal
just setup      # install the interface packages
just smoke      # build the program and check its start with a hidden window
just package    # build the installer (Windows)
```

## Benchmarks

Median strip length of five seeds, 10 s per run, on a Ryzen 5 7600. sparrow uses three threads, so three threads are the fair comparison. A negative difference means that PASTAL is shorter.

| Instance | sparrow | PASTAL, 3 threads | Difference |
|---|---:|---:|---:|
| albano | 10051.95 | 9979.37 | -0.72 % |
| dagli | 59.98 | 59.16 | -1.37 % |
| fu | 31.93 | 31.29 | -1.99 % |
| jakobs1 | 11.01 | 11.00 | -0.06 % |
| jakobs2 | 24.00 | 23.99 | -0.04 % |
| mao | 1762.11 | 1750.52 | -0.66 % |
| marques | 78.03 | 77.69 | -0.43 % |
| shapes0 | 60.56 | 60.00 | -0.92 % |
| shapes1 | 55.07 | 54.00 | -1.93 % |
| shirts | 62.17 | 62.25 | +0.13 % |
| swim | 5990.42 | 6015.26 | +0.41 % |
| trousers | 241.71 | 245.32 | +1.50 % |

This does not make PASTAL better than sparrow. sparrow wins on the three instances with the most pieces, longer runs were not compared, and seeds differ by up to five per cent. The method, the remaining figures and the caveats are in [docs/benchmarks.md](docs/benchmarks.md).

## Running tests

```sh
just check      # everything below
just rust       # format, clippy, unit, property and workflow tests
just ui         # type check, lint and unit tests of the interface
just e2e        # browser tests against the real commands, headless
just deny       # licences, advisories and sources of all packages
```

The browser tests do not use invented answers: a small bridge connects the page to the same Rust commands as in the program. If port 4173 is taken, set `PASTAL_PORT`.

## CI

- **rust:** on Windows and Linux: format, clippy with warnings as errors, all Rust tests; on Windows also the start of the program with a hidden window.
- **ui:** type check, lint, unit tests, and browser tests with accessibility checks.
- **supply-chain:** licences, advisories and sources.
- **fuzz:** random files against the DXF reader for 30 minutes and against the project loader for 10, weekly and when these parts change.
- **release:** builds the installer, installs it, starts the program hidden, removes it again, and drafts a release for a version tag.

## Security notes

- **Pattern and project files are hostile input.** Sizes and counts are limited, damaged values are reported, and both readers are fuzzed.
- **The page has no file access.** Files are chosen in dialogs of the system; the page only learns their names.
- **Spreadsheet formulas are disarmed.** Names in the CSV report come from files of other people; cells that look like formulas get an apostrophe.
- **Licences travel along.** The installer contains the notices of all packages.

## Project status

| Phase | Scope | Status |
|---|---|---|
| 0 | Workspace, desktop shell, CI, fonts | Done |
| 1 | Geometry and the independent validator | Done |
| 2 | DXF import with a complete report | Done |
| 3 | Nesting search and benchmark | Done |
| 4 | Rules of the cloth | Done |
| 5 | Cut planning | Done |
| 6 | Projects, recovery, screens and the marker editor | Done |
| 7 | Printing, cloth report, installer | Done |

### Known limitations

- **No real pattern file has been read yet.** The reader was tested with files that were written for this project after public descriptions of the format. Compare a few measurements on first use.
- **Plotter files were read back, but not drawn on a real plotter.**
- **The printer decides the final size.** The program cannot see whether the driver scales the page, which is why there is a square to measure.
- **Plans for large orders are not proven** to be the best ones; the screen says so.
- **ASCII DXF only.** DWG and binary DXF are refused with an explanation.
- **No installer for Linux or macOS.** Linux is covered by the tests only.

## Project structure

```text
pastal/
├── app/                   Interface (Svelte), browser tests, scripts
│   └── src-tauri/         Desktop shell: commands, dialogs, autosave
├── crates/
│   ├── pastal-geom/       Micrometres, outlines, the validator
│   ├── pastal-model/      Patterns, cloth, orders, plans
│   ├── pastal-io/         DXF in; PDF, HPGL, CSV and SVG out
│   ├── pastal-solver/     Nesting search
│   ├── pastal-planner/    Cut plans
│   ├── pastal-store/      One SQLite file per order
│   ├── pastal-project/    The work on one open order
│   └── pastal-cli/        Runs without a window, for benchmarks
├── benches/               Comparison with sparrow
├── fixtures/              Synthetic pattern files
├── fuzz/                  Fuzz targets
└── docs/                  Architecture, decisions, formats, benchmarks, guide
```

## Documentation

| Document | Contents |
|---|---|
| [docs/architecture.md](docs/architecture.md) | Crates, all commands and events, coordinates |
| [docs/domain/geometry.md](docs/domain/geometry.md) | What a valid marker is and how it is measured |
| [docs/formats/dxf.md](docs/formats/dxf.md) | Layers, texts and repairs of pattern files |
| [docs/benchmarks.md](docs/benchmarks.md) | Method, results, caveats |
| [docs/guide/kullanim-kilavuzu.md](docs/guide/kullanim-kilavuzu.md) | User guide, in Turkish |
| [docs/adr/](docs/adr/) | Decisions: [0001](docs/adr/0001-rust-and-tauri.md) Rust with a Tauri shell, [0002](docs/adr/0002-jagua-rs.md) jagua-rs as the collision engine, [0003](docs/adr/0003-integer-micrometres.md) integer micrometres, [0004](docs/adr/0004-determinism.md) determinism, [0005](docs/adr/0005-desktop-only.md) desktop only, no network, [0006](docs/adr/0006-own-dxf-reader.md) own DXF reader, [0007](docs/adr/0007-cut-planning-search.md) cut planning, [0008](docs/adr/0008-work-without-a-window.md) work without a window, [0009](docs/adr/0009-output-files.md) output files |
| [docs/DECISIONS.md](docs/DECISIONS.md), [docs/BACKLOG.md](docs/BACKLOG.md) | Small decisions, and ideas outside the scope |

## License

Apache-2.0, see [LICENSE](LICENSE). The bundled fonts are under the SIL Open Font License 1.1.
