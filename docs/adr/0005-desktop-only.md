# 0005: Desktop only in v1

Status: accepted, 2026-12-23

## Context

Pattern files belong to the customer of the workshop. Workshops often have poor internet access.

## Decision

Version 1 is a desktop application without any network access: no account, no telemetry, no update check, no web version.

The content security policy names only the application itself and its command channel, the window can navigate only to the application's own pages, and the capability file grants event listening and nothing else. Tests fail if this changes.

## Consequences

- Updates are installed by hand, from a file.
- The interface may use only assets that are part of the package, including fonts.
- The build downloads its dependencies once. The message format plugin of the translation compiler is a pinned package too, because its default configuration downloads and runs a script from a CDN on every build.
