# PASTAL

**An offline desktop workstation for garment workshops: it is being built to read pattern files, plan the cut and lay the pieces out on the cloth with as little waste as possible.**

English | [Türkçe](README.tr.md)

> **Status.** A pattern file can be read, its open questions answered, the cloth described, the cut planned and every marker searched, edited by hand and checked by an [independent validator](docs/domain/geometry.md); see the [benchmarks](docs/benchmarks.md). Printing and the cloth report are not implemented yet.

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
