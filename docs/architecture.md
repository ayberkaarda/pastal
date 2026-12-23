# Architecture

```text
pastal-geom      micrometres, outlines, the validator
pastal-model     patterns, cloth, orders, plans, the saved project
pastal-io        DXF in; PDF, HPGL, CSV and SVG out
pastal-solver    markers            pastal-planner   cut plans
pastal-store     one SQLite file per order
pastal-project   the work on one open order
app/src-tauri    commands and events
app/src          the page
```

Every crate only uses crates above it, except that the solver and the planner do not know each other.

## Commands

`app/src-tauri/src/commands.rs` lists them. Arguments and results are described by the types in `app/src/lib/bindings`, which are generated from Rust (`just types`). Argument names are written in camel case on the page; fields inside the types keep their names.

| Command | Arguments | Result |
|---|---|---|
| `list_orders` | | `OrderCard[]` |
| `open_order` | `id` | `OrderView` |
| `close_order`, `save_project` | | |
| `get_order` | | `OrderView` |
| `get_drawings` | | `ShapeView[]`, one per piece |
| `list_checkpoints` | | `CheckpointView[]` |
| `restore_checkpoint` | `id` | `OrderView` |
| `import_dxf`, `import_dropped` | | `ImportResult` |
| `confirm_import` | `unit` | `ImportResult` |
| `rename_order` | `name` | `OrderView` |
| `set_unit` | `unit` | `OrderView` |
| `set_layer` | `name`, `decision` | `OrderView` |
| `answer_question` | `pieces`, `question`, `answer` | `OrderView` |
| `take_answer_back` | `pieces`, `question` | `OrderView` |
| `set_included` | `pieces`, `included` | `OrderView` |
| `set_rules` | `pieces`, `rules` | `OrderView` |
| `set_cloth` | `cloth` | `OrderView` |
| `set_quantities` | `lines` | `OrderView` |
| `set_room` | `room` | `OrderView` |
| `plan_cut` | | starts a job |
| `choose_plan` | `plan` | `OrderView` |
| `get_marker` | `marker` | `MarkerView` |
| `get_marker_shapes` | `marker` | `MarkerShapes` |
| `start_nesting` | `marker`, `seconds` | starts a job |
| `cancel_nesting` | | stops any job |
| `apply_edit` | `marker`, `edit` | `MarkerView` |
| `probe_placement` | `marker`, `placement`, `x`, `y`, `degrees` | `ViolationView[]` |
| `validate_marker` | `marker` | `CheckView` |
| `prepare_output` | `marker`, `format`, `texts` | `OutputView`; makes the file in memory |
| `get_output_page` | `page`, `scale` | `PageImage`, drawn from that file |
| `export_marker` | `name` | `SavedFile`, or nothing if the dialog was cancelled |
| `get_report` | | `ReportView` |
| `export_report` | `name`, `report`, `format` | `SavedFile`, or nothing |

A failed command returns a `CommandError`. Its `message_key` is `error_` and its code; all codes are in `crates/pastal-project/src/error.rs` and `app/src-tauri/src/desk.rs`.

## Events

| Event | Payload |
|---|---|
| `file://hover` | whether a file is held over the window |
| `file://dropped` | `DroppedFile`; read it with `import_dropped` |
| `plan://progress`, `plan://finished` | `PlanProgress`, `PlanFinished` |
| `nesting://progress`, `nesting://improved`, `nesting://finished` | `SearchProgress`, `SearchPreview`, `SearchFinished` |
| `project://saved` | `Saved` |

There is at most one job at a time. If the order is changed while a job runs, its result is refused with `changed_meanwhile`.

## Coordinates

Pieces are drawn with their grain along x. A placement mirrors the piece at the x axis (y changes its sign), turns it counterclockwise, and moves it. x runs along the cloth, y across it, and y points up.
