# Agent instructions

Read and follow [CLAUDE.md](CLAUDE.md) before working. Its architecture, container-only tooling,
testing and documentation rules apply to every AI agent.

Always work in a separate Git worktree and task branch.
Do not implement changes in the user's existing workspace or mix unrelated tasks into a PR.

Application usage documentation lives in `docs/guide/` ([ADR 0108](docs/adr/0108-guides-in-the-repository.md)).
Keep it focused on usage guides: setup, controls, settings, rider workflows and troubleshooting.
Update affected guides and screenshots in the same PR when those user tasks change.
Do not add implementation explanations, scenery feature descriptions, rendering or map-data
limitations, visual bug-fix notes, per-PR summaries or scenery regeneration notices. A visual
feature addition or internal change is not a reason to edit the guides: update them only when a
rider's setup, controls, settings, workflow or troubleshooting instructions change. Keep road
surfaces, estimated widths, scenery generation, technical details, validation and review images
in developer documentation and the PR instead. The general documentation-update rule does not
override this scope; do not invent a usage-guide section to satisfy it.
Keep developer documentation, requirements, roadmap, ADRs and credits current too.

Write the brand name as velo^orbit in the guides. Link guides and their pictures by relative
paths, and run `make guide-check` (part of `scripts/check.sh`) before finishing.

More: [Usage guides](docs/development.md#usage-guides).
