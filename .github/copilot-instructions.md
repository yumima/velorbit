# Reviewing Velorbit pull requests

Velorbit is an offline-first indoor cycling app: Rust in `core/` holds all logic, Godot in `app/`
only presents it. Review against the project's rules in `CLAUDE.md`, and look first for:

- correctness bugs, and behaviour that does not match the requirement (`docs/requirements/R*.md`)
  the change names;
- logic, physics, device or data handling in GDScript instead of Rust;
- a change that would stop a released world (`.oqx`) or course (`.oqc`) from opening or riding
  as before;
- user-facing text not passed through `tr()`, or missing from the German translation;
- new network calls missing from the list under "When velo^orbit needs the internet" in
  `docs/guide/Getting-started.md`;
- new dependencies, and versions that are not the latest stable release;
- docs the change makes wrong (README, `docs/`, ADRs, `docs/velorbit/PLAN.md`).

Leave style to `rustfmt`, `clippy`, `gdformat` and `gdlint`, which CI runs.
