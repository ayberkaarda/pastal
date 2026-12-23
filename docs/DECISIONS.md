# Decisions

Small decisions that are cheap to reverse. Larger ones are in `docs/adr`.

| Date | Decision | Reason |
|---|---|---|
| 2026-12-23 | Companion packages added: `@eslint/js`, `@types/node`, `@inlang/plugin-message-format`, `tauri-build` | Required by listed packages; none of them reaches the user |
| 2026-12-23 | The dialog and fs plugins are resolved but not registered | A plugin is registered in the phase that needs it, together with its permissions |
| 2026-12-23 | Sofia Sans is bundled from `@fontsource`, with its OFL-1.1 licence text in the package | The design uses it, and the app may not load fonts from the internet |
| 2026-12-23 | `--smoke-test` starts the app with a hidden window and ends after the first render | Start-up can be checked in CI and without disturbing the user |
| 2026-12-23 | `unwrap`, `expect` and `panic!` are lint errors | No input may stop the program |
| 2026-12-23 | An overlap is measured by its width, not by its area or depth | Width decides whether a knife cuts into the neighbour; see `docs/domain/geometry.md` |
| 2026-12-23 | No general offset function yet | Nothing needs one: the solver has its own separation distance and the validator measures distances |
| 2026-12-23 | Outlines have no holes | Pattern pieces are cut along one closed line; inner lines are marks, not cuts |
| 2026-12-23 | The project is licensed under Apache-2.0 | Decision of the owner; the MPL-2.0 engine is used unmodified |
