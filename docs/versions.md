# Version report

Checked on 2026-12-23. All sets were resolved together and are locked in `Cargo.lock` and `app/pnpm-lock.yaml`.

| Tool | Version | Result |
|---|---|---|
| Rust | 1.100.1 | installed through `rust-toolchain.toml` |
| Node.js | 26.15.1 | installed; build time only |
| pnpm | 12.30.1 | installed |
| cargo-deny | 0.22.3 | installed |
| just | 1.60.0 | installed; not in the original table |

Every crate and package of the version table resolves at the listed version. There is exactly one copy of `geo` (0.33.1).

Companions that were added:

| Package | Version | Needed by |
|---|---|---|
| tauri-build | 2.8.1 | tauri 2.13.1 |
| @eslint/js | 10.0.1 | eslint |
| @types/node | 26.6.12 | configuration files in TypeScript |
| @inlang/plugin-message-format | 4.5.0 | @inlang/paraglide-js; the version it uses by default |
| @fontsource/sofia-sans, @fontsource/sofia-sans-condensed | 5.3.1 | the approved design; OFL-1.1 |
