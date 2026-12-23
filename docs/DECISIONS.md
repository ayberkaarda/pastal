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
| 2026-12-23 | Pattern files in the repository are generated, never taken from a customer | No real file is available; the documentation says so |
| 2026-12-23 | `Quantity: 1,2` is read as one drawn and two mirrored pieces | The standard says right and left; which of both is drawn is not defined |
| 2026-12-23 | A piece is turned by the smallest angle that lays its grain line along the fabric | The direction of the line is not reliable in practice, and all pieces of a style have to keep their common direction |
| 2026-12-23 | `encoding_rs` added (Apache-2.0 or MIT, and BSD-3-Clause) | Turkish piece names in Windows code pages; it was in the lockfile already |
| 2026-12-23 | `libfuzzer-sys` added outside the workspace (MIT or Apache-2.0, and NCSA) | Fuzzing in CI only; it never reaches the user |
| 2026-12-23 | The solver moves the sides of its shapes inwards by up to 0.02 mm | The engine treats touching sides as a collision, and pieces that exactly fill the width have to fit; the validator still judges the original outlines |
| 2026-12-23 | Some positions are tried because they line up with other pieces | Random positions practically never lay straight sides exactly together |
| 2026-12-23 | The solver and the collision engine are optimised in test builds | Without it the property tests take minutes; the internal checks stay on |
| 2026-12-23 | `rand`, `rand_chacha` and `rayon` are also used by the planner | They were already in the program for the solver |
| 2026-12-23 | A round of planning is always finished, even beyond the nesting budget | Otherwise a plan would contain a guessed length |
| 2026-12-23 | The fs plugin was removed | Rust reads and writes the files itself, so the page needs no access |
| 2026-12-23 | A dropped piece moves by up to 12 mm to get free of its neighbours | "Snap to contact" in the plan; arrows with a modifier slide a piece until it touches |
| 2026-12-23 | Only the pieces of the most common material are cut at first | A file often holds lining and interfacing, which lie on another cloth; the user can include them |
| 2026-12-23 | `@axe-core/playwright` added (MPL-2.0) | Accessibility checks in the browser tests only; it never reaches the user |
| 2026-12-23 | The texts of a running search do not call its preview valid | A marker is judged by the validator when the search ends, not before |
| 2026-12-23 | Geometry is optimised in development builds | Judging a marker with 400 pieces takes 0.3 s without it |
