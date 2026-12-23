# 0001: Rust with a Tauri shell

Status: accepted, 2026-12-23

## Context

Nesting is a long, parallel, geometry-heavy search. It has to run on an ordinary workshop PC without internet, next to an editor that stays responsive.

## Decision

The domain, solver and file handling are Rust crates. Tauri hosts a Svelte interface that is built to static files. The interface contains no business rules; it calls commands and listens to events.

## Consequences

- One language covers geometry, solver and storage, and the crates run headless in tests and in the CLI.
- The app depends on the system WebView. On Windows that is WebView2, and the installer has to handle a machine without it.
- Commands, events and their types are a contract. Types are generated from Rust, and CI fails when they are stale.
