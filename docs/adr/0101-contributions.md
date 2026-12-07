# ADR 0101 — Contributions: CLA, review and owner approval

- Status: accepted
- Date: 2026-12-07

## Context

Velorbit is GPL-3.0-or-later and its maintainer wants to be able to publish it where extra
terms apply, such as app stores, which needs a section 7 permission from every copyright holder
(see upstream ADR 0045 for the same question in ORQWA). The maintainer also wants every change
reviewed by GitHub Copilot and approved by them before it reaches main.

CLA Assistant's GitHub Action, the usual tool, is archived; the hosted cla-assistant.io app
needs the maintainer to set it up in its own web interface and keeps signatures outside the
repository.

## Decision

- **The agreement.** [CLA.md](../../CLA.md), a licence grant limited to the GPL as in ADR 0045:
  contributors keep their copyright, the maintainer may add GPL section 7 permissions, Velorbit
  stays free software. It covers past contributions too, and accepts AI-assisted work its
  contributor directed and reviewed.
- **Accepting it.** A contributor comments one fixed sentence on a pull request. The workflow
  `.github/workflows/cla.yml` (GitHub's `actions/github-script`, no third-party action) checks
  the pull request's author, every commit's author and every co-author a commit names for that
  sentence, on a line of its own (a quote of it does not count), in a comment on any of the
  repository's pull requests. It reads the repository's comments rather than searching them, so
  an acceptance counts at once, and an acceptance given, edited or deleted checks every open pull
  request again. It comments what is missing and sets the commit status `CLA`. The comments are
  the record; nothing is written to the repository. Bots, the maintainer, who holds the grant,
  and Claude's co-author credit, an AI assistant the contributor directed (CLA.md), are exempt.
  A co-author or committer known only by an email no GitHub account shows is asked to link it.
  It runs when the `CLA trigger` workflow is requested for any pull request, docs-only ones
  included (`workflow_run`), and on comments, as main has it, so that it may comment on pull
  requests from forks; it never checks out their code.
  (Amended 2026-12-07: first `pull_request_target`, which GitHub blocks on public repositories
  unless allowed in the Actions settings, so the check never ran.)
- **Review.** `.github/CODEOWNERS` names the maintainer for every file. Main's ruleset requires
  a code owner's approval, a Copilot review on every push (guided by
  `.github/copilot-instructions.md`), resolved review threads, the `CLA` status and the build
  checks, and allows squash merges only. (Amended 2026-12-07: CI runs on demand, not on every
  push, to keep the number of full builds down; the maintainer runs it on a pull request's
  branch when it is ready, and a release is a run of it on main. The checks belong to
  the commit they ran on, so a run started by hand meets the required checks. Releases: ADR
  0103.)
- **The maintainer's own pull requests.** GitHub does not let anyone approve their own pull
  request, so the repository admin role may bypass the ruleset, through pull requests only. The
  maintainer still merges through pull requests that passed the checks and Copilot's review.

## Consequences

- A first-time contributor sees what to do in a comment on their pull request, and signs once.
- An agreement a lawyer has not reviewed governs contributions; the maintainer may revise it
  before the first outside contribution, which is easy while nobody has signed.
- A commit whose author email is not linked to a GitHub account blocks the CLA check until it is.
