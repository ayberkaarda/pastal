# 0004: Determinism contract

Status: accepted, 2026-12-23

## Context

A workshop that repeats an order expects the same marker. A bug report is only useful if the run can be repeated.

## Decision

`result = f(input, seed, iteration budget, engine version)` on the same platform and build.

- The budget counts iterations, not time.
- Each restart gets its own seed, derived from the main seed and the restart index, and its own `ChaCha` stream. Restarts share nothing while they run.
- The best result is chosen by `(length, restart index)`, so the order in which threads finish does not matter.
- Collections with a random iteration order are not used where the order can reach the result.

A mode limited by wall-clock time exists for the interface. It is labelled as not reproducible.

## Consequences

- Results may differ between platforms or builds, because floating-point code may be compiled differently. We do not promise more than we can test.
- Every stored run keeps its seed, budget and engine version.
