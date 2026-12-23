# 0007: Exact cut planning for small orders, a search for larger ones

Status: accepted, 2026-12-23

## Context

The plan was to solve cut planning with an integer model over a bounded list of size ratios. `microlp` proves the optimum on small orders. With 250 ratios and two colours it returned its starting plan of 23 lays, although four lays are enough.

## Decision

Up to 60 ratios the integer model decides. Above that, simulated annealing changes ratios and plies together, for each number of lays. The result says whether it is proven.

A stronger integer solver was the alternative. The common ones are written in C or C++ and would need another toolchain and more notices in the installer.

## Consequences

- Plans for larger orders are good but not proven, and the interface says so.
- The annealing counts steps and has fixed seeds, so the same order gives the same plans.
- Both ways are tested against each other.
