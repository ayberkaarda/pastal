# 0006: Own reader for DXF

Status: accepted, 2026-12-23

## Context

The plan named the `dxf` crate. The import must not drop anything silently, and every remark should name a line in the file. A probe of `dxf` 0.6.2 showed:

| Input | Result |
|---|---|
| An unknown element | dropped without a message |
| A `LINE` whose coordinate is `abc` | dropped without a message, `Ok` is returned |
| A coordinate `nan` | returned as a number |
| `1,5` instead of `1.5` | the whole file is refused, with a message about something else |
| Anything | no line numbers on the elements |

A dropped `LINE` can be a part of a cut line, or a notch that nobody misses until the fabric is cut.

## Decision

`pastal-io` splits the file into group codes itself and interprets the dozen element types that patterns use. Everything else is reported with its line. The format of ASCII DXF is simple: pairs of lines, a number and a value.

The `dxf` crate stays as a development dependency. A test compares both readers on the shirt pattern: the same blocks, elements, layers and vertex counts.

## Consequences

- Limits for size, elements and points are checked while reading.
- The shipped program has fewer dependencies: `dxf` also brings an image library.
- Binary DXF is not supported. It is recognised and refused with a clear message.
- The reader is fuzzed for 30 minutes whenever it changes.
