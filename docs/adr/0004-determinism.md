# 0004: Determinism contract

Status: accepted, 2026-12-23

## Context

A workshop that repeats an order expects the same marker. A bug report is only useful if the run can be repeated.

## Decision

`result = f(input, seed, iteration budget, engine version)` on the same platform and build.

- The budget counts moves, not time.
- Each restart gets its own `ChaCha` stream, chosen by the restart index under the main seed. Within a round, restarts share nothing.
- A run has ten rounds. All restarts finish a round before anything is exchanged. Then the worse half continues from the markers of the better half. The ranking is by `(length, restart index)`, so it does not depend on which thread was faster.
- The best result is chosen by `(length, restart index)`, so the order in which threads finish does not matter.
- Collections with a random iteration order are not used where the order can reach the result.

A mode limited by wall-clock time exists for the interface. It is labelled as not reproducible.

## Consequences

- Results may differ between platforms or builds, because floating-point code may be compiled differently. We do not promise more than we can test.
- Every stored run keeps its seed, budget and engine version.
