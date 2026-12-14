# ADR 0108 — The usage guides live in the repository

- Status: accepted
- Date: 2026-12-13
- Supersedes ADR 0015; amends ADR 0046 and ADR 0100

## Context

ORQWA keeps its rider guides in a GitHub wiki: a separate Git repository, checked out as the
`wiki/` submodule, edited on a `docs/<change>` branch named in the application PR and published
by a workflow once the PR reaches `main` (ADR 0015, ADR 0046). Velorbit kept that machinery when
it forked, but none of it pointed at Velorbit: the submodule, the publisher and the guides' links
named ORQWA's wiki, which Velorbit cannot write to, and Velorbit had no publish workflow. Guide
edits made with Velorbit's features stayed on local branches and reached no rider, and riders
were sent to ORQWA's wiki for what the two apps share (ADR 0100).

A wiki of its own would need its Git repository created by hand on GitHub, the submodule, the
branches and a publish workflow run on every PR, against Velorbit's aim of few CI runs.

## Decision

- The guides are Markdown files in `docs/guide/`, the wiki's pages as they were when Velorbit
  forked (ORQWA's wiki at 05fbae8) with the guide edits Velorbit made since. Home is the folder's
  `README.md`; the wiki's sidebar and footer are folded into it.
- The brand name in the guides is velo^orbit. The README says it is derived from ORQWA, what is
  new or changed in velo^orbit, and what comes from ORQWA without change.
- Guides link each other and their pictures by relative paths, so the guides as of any commit or
  tag are whole. Each release's page links to `docs/guide/README.md` at its tag (R391); the app
  and other docs link the guides on `main`.
- A guide changes in the same PR as the code it describes. No submodule, branch or publish step.
- `scripts/guide/check.py` (`make guide-check`, part of `scripts/check.sh`) checks the guides'
  links, pictures and headings offline, that every guide is linked from the README, that links
  into the guides from elsewhere in the repository land on a heading, and that none goes to a
  wiki.

## Consequences

- `main` may describe a feature before it is released; riders following a release's link read
  the guide of the version they install.
- Guides are read on GitHub's file view rather than a wiki with a sidebar. They can be shown on
  the project's site later from the same files.
- The `wiki/` submodule, `.gitmodules`, `scripts/wiki/` and the `make wiki-*` targets are gone,
  and ADR 0046's rule about the wiki pointer no longer applies.
