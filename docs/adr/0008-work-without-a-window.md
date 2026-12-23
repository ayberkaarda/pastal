# 0008: The work on an order does not know about the window

Status: accepted, 2026-12-23

## Context

The application has to survive a crash, undo every edit, and never export an invalid marker. These promises can only be tested well without a window, and a browser test against invented answers proves little.

## Decision

- `pastal-project` holds one open order: decisions, cloth, plan, markers, undo, and saving. It returns views in millimetres and knows nothing about Tauri.
- `app/src-tauri` passes calls on (`desk.rs`, `commands.rs`) and sends events for long work. No command takes a path. Files are chosen in dialogs of the process or dropped on the window, and the page only learns their names.
- Planning and searching work on a copy of the order. Their result is only accepted if the order did not change in the meantime.
- Every change returns the whole order without its drawings, or the whole marker. The page never calculates a state by itself.
- An order is one SQLite file. Changes are saved within a second, each time in one transaction. A file that is still marked as in use when the program starts belongs to an interrupted session.
- The browser tests use the real commands. `examples/bridge.rs` serves them on the local computer; the application does not contain it.

## Consequences

- One test process can be killed while it saves, and the next one shows what is left.
- Marker files stay small, but a change writes all of the order again. With 400 pieces this takes a few milliseconds.
- Pattern files are kept inside the order and read again when a decision changes. This is slower than changing the pieces in place, but every decision can be taken back exactly.
