# Contributing to Velorbit

Bug reports from rides are the most useful contribution: open an issue with the trainer model, what you
did and what happened.

Code: setup and checks are in [docs/development.md](docs/development.md), conventions in
[CLAUDE.md](CLAUDE.md), architecture decisions in [docs/adr/](docs/adr/) and third-party assets in
[docs/CREDITS.md](docs/CREDITS.md). Contributions are accepted under the project's licence,
GPL-3.0-or-later.

## Before your pull request is merged

1. **Accept the [Contributor License Agreement](CLA.md)**, once: comment on your pull request with
   this line, on a line of its own (it then counts on all your pull requests):

   ```
   I have read the Velorbit CLA and I agree to it.
   ```

   You keep your copyright; the agreement lets Velorbit stay under the GPL as it changes. The
   pull request's **CLA** check tells you who still needs to accept it, co-authors named in
   `Co-authored-by:` lines included. Commit with an email address linked to your GitHub account,
   so the check knows the commits are yours.
2. **Pass the checks.** CI does not start by itself: the maintainer runs the checks (tests,
   lint, Godot smoke tests) on your branch once the change is ready for review, and the
   Windows, macOS and Linux builds come with the next release. Run `scripts/check.sh` first
   (see [docs/development.md](docs/development.md)), so that run passes.
3. **Review.** GitHub Copilot reviews every push, and the maintainer approves the change. Answer
   or resolve every review thread.

Pull requests are squash-merged, so write the title as a
[Conventional Commit](https://www.conventionalcommits.org/) (`feat: …`, `fix: …`, `docs: …`).

If you submit something that isn't your own work, such as vendored code, models or map data, name its
source and licence in the pull request.

Fixes that also apply to ORQWA are worth offering upstream at https://github.com/ORQWA/ORQWA (which
asks for its own CLA).
