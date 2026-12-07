# 0103 — Releases from main, by one command

Status: accepted, 2026-12-07

## Context

Releasing 0.9.0 took most of a day for an hour's work. Every push to a pull request and to
main started a full build of every platform, so four open pull requests competed for the few
hosted macOS runners and cancelled each other's runs. A release was a pushed tag: the tag
existed before anything had built, and any failure meant waiting for the whole run, rerunning
by hand and, for a failure in the code, deleting or replacing the tag. Most failures were
GitHub's (no macOS runner for 18 minutes, a Windows runner past its 60 minutes, an outage),
yet they stopped the release like a failed test did. The tag's run also fuzzed and built an
Android app no release ships, and saved its caches under the tag, where no later run can read
them, while the Android and fuzz caches filled most of the repository's 10 GB and pushed the
Windows and macOS build caches out: those builds then ran cold, three times as long.

## Decision

- **CI runs on demand** (ADR 0101's amendment of 2026-12-07): `gh workflow run ci.yml --ref
  <branch>` or Actions → CI → Run workflow, on a pull request's branch when it is ready. Such
  a run checks the code in the dev container only (formatting, clippy, tests, licences, lint,
  the Godot smoke tests); `-f full=true` adds the Windows, macOS and Linux packages and the
  fuzzing, for a change with a platform risk (amended 2026-12-07, after 0.9.1). Platform
  breakage otherwise shows in the release run, which is always full: fix it on main and run
  the release again. Jobs a run leaves out count as passed for the required checks.
- **A release is a CI run on main with `release` set**, started by
  `scripts/release/release.sh <version>`. A release holds whatever was merged since the last;
  any number of pull requests. The script sets the version when main does not say it yet (a
  pull request merged at once: the release run is its CI), starts the run, follows it, reruns
  the jobs GitHub could not run (up to twice) and checks the release at the end. Run again
  after a fix, it goes on from where it stopped.
- **The tag comes last.** The `release` job creates `v<version>` on the commit built, with the
  release, only after every check and build passed. A draft left by a failed upload takes the
  next run's commit.
- **A release run builds what a release ships**: the checks and the macOS, Windows and Linux
  packages. Fuzzing runs in full runs only.
- **Rust build caches are saved from main only**, where every branch can read them.
- **Windows may take 90 minutes**: 35 is usual on a cold cache, and a slow runner should not
  fail a release.

## Consequences

- One full run per release instead of one per push, and none for the version bump.
- GitHub's own failures cost a rerun the script starts, not a person's attention.
- Main's commit is what is released: there is no tag pushed by hand to get wrong, and no tag
  ever names a commit that did not build.
- `scripts/release/release.sh` needs `gh` signed in with rights to merge into main and to start
  workflows: the maintainer's.
