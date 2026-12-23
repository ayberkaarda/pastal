# PASTAL

**An offline desktop program for garment workshops. It reads pattern files, plans the cut, lays the pieces out on the cloth with as little waste as possible, and prints the marker at full size.**

English | [Türkçe](README.tr.md)

![A marker in the editor, with a piece selected](docs/images/marker-en.png)

## What it does

1. **Reads AAMA and ASTM pattern files (DXF).** What the file leaves open is asked, not guessed: the unit, the grain line, the quantity, open contours, unknown layers. Every repair is listed.
2. **Follows the rules of the cloth.** Nap, stripes and checks, shrinkage, flaws, face-to-face spreading, a limit for the tilt of every piece.
3. **Plans the cut.** Sizes and colours are combined into lays with an integer program, on lengths that were really nested. The plan says whether it is proven to be the best one for these lengths.
4. **Nests.** Our own search on top of the collision engine `jagua-rs`, compared with sparrow in the [benchmarks](docs/benchmarks.md), including the instances where sparrow is better.
5. **Checks every marker** with an [independent validator](docs/domain/geometry.md) that works on integers and shares no code with the search. Only a marker that it has accepted can be printed; the types do not allow anything else.
6. **Lets people correct it** with mouse or keyboard, lock pieces and search again around them.
7. **Prints at full size:** A4 or A3 sheets, a roll, or HPGL for plotters, and a cloth report as PDF and CSV. The preview is drawn from the finished file.

![The cloth report of an order](docs/images/report-en.png)

## Install

Download the installer for Windows from the [releases](https://github.com/ayberkaarda/pastal/releases). It is not signed, so Windows warns about an unknown publisher; `SHA256SUMS.txt` has its checksum. The [user guide](docs/guide/kullanim-kilavuzu.md) is in Turkish.

## Known limits

- The pattern reader was tested with synthetic files that were written for this project after the published descriptions of the format, not with files from real customers. See [the notes on the format](docs/formats/dxf.md).
- Plotter files were read back and compared, but not drawn on a real plotter.
- The program cannot know whether a printer scales the page. The first page has a 100 mm square to measure.
- There is no installer for Linux or macOS. The tests run on Linux as well.

## Requirements

- Rust (the pinned toolchain is installed by `rustup` on first use)
- Node.js 26.15.1 and pnpm 12.30.1
- `just` and `cargo-deny` 0.22.3
- Windows with WebView2, or Linux with the packages Tauri needs

## Commands

```sh
just setup    # install the UI packages
just check    # everything CI checks
just smoke    # build the app and check its start-up with a hidden window
just package  # build the Windows installer
```

## Layout

| Path | Content |
|---|---|
| `crates/pastal-geom`, `crates/pastal-model` | Geometry, validator and domain model, without I/O |
| `crates/pastal-solver`, `crates/pastal-planner` | Nesting search and cut planning |
| `crates/pastal-io`, `crates/pastal-store` | Pattern files, output formats, project files |
| `crates/pastal-cli` | Headless runs and benchmarks |
| `app` | Desktop shell and interface |
| `docs/adr` | Why it is built this way |

## Licence

Apache-2.0, see [LICENSE](LICENSE). The bundled fonts are under the SIL Open Font License 1.1.
