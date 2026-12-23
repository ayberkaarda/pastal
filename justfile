set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-Command"]

# List the available recipes.
default:
    @just --list

# Install the pinned UI packages.
setup:
    pnpm --dir app install --frozen-lockfile

# Everything CI runs, except packaging.
check: ui rust types-check deny e2e

# Format, lint and test the Rust workspace.
rust: _frontend
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked

# Build, type-check, lint and test the UI. The build also compiles the messages.
ui: _frontend
    pnpm --dir app check
    pnpm --dir app lint
    pnpm --dir app test

# Write the TypeScript types generated from Rust.
types:
    node app/scripts/types.mjs --write

# Fail if the generated TypeScript types are stale.
types-check: _frontend
    node app/scripts/types.mjs

# Licences, advisories, duplicate versions and sources.
deny:
    cargo deny --locked check

# Browser tests against the web build and the real commands, headless.
e2e: _frontend
    cargo build --locked -p pastal-app --example bridge
    pnpm --dir app e2e

# Build the desktop app and check its start-up without showing a window.
smoke: _frontend
    pnpm --dir app tauri build --debug --no-bundle
    node app/scripts/smoke.mjs

# Build the installer for Windows, with the licences of all packages.
package:
    node app/scripts/notices.mjs target/THIRD-PARTY-NOTICES.txt
    pnpm --dir app tauri build --config src-tauri/tauri.release.json

_frontend:
    pnpm --dir app build
