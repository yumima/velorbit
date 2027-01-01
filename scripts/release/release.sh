#!/usr/bin/env bash
# Releases main as Velorbit <version>, from start to finish:
#
#   scripts/release/release.sh 0.9.1
#
# 1. Sets the version, if main does not say it yet: a pull request from release/<version>,
#    merged at once (the release run below is its CI).
# 2. Starts CI on main as a release, unless one for main's commit is under way or done.
# 3. Follows it. A job GitHub could not run (no runner came, it ran out of time, the runner
#    went away) is run again, up to twice; a failed build or check stops the release.
# 4. Checks the release: published, every package there, its tag on the commit that was built.
#
# Run it again after fixing a failure: it goes on from where it stopped. A fix merged to main
# meanwhile is a new commit, so a new release run starts, and the tag follows it.
set -euo pipefail

version="${1:?Usage: scripts/release/release.sh <version>, such as 0.9.1}"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || {
    echo "\"$version\" is not a release version such as 0.9.1" >&2
    exit 1
}
# Each part runs 0 to 10, then rolls over into the next: 0.9.10, 0.10.0, … 0.10.10, 1.0.0.
IFS=. read -r major minor patch <<<"$version"
for part in "$major" "$minor" "$patch"; do
    [ "$((10#$part))" -le 10 ] || {
        echo "\"$version\": each part of a version runs from 0 to 10 (after 0.9.10 comes 0.10.0)" >&2
        exit 1
    }
done
tag="v$version"
root="$(git rev-parse --show-toplevel)"
cd "$root"
repo="$(gh repo view --json nameWithOwner --jq .nameWithOwner)"
# What every release carries (scripts/release/publish.sh), and the checksums; with the Android app
# once the repository variable ANDROID_RELEASE turns it on (docs/velorbit/android-release.md).
packages=9
# Not `gh variable get`: not every gh has it.
if [ "$(gh api "repos/$repo/actions/variables/ANDROID_RELEASE" --jq .value 2>/dev/null)" = true ]; then
    packages=10
fi
# Runs of the same release that may follow one another after GitHub's own failures.
attempts=3

say() { printf '\n== %s\n' "$*"; }

if [ "$(gh release view "$tag" --json isDraft --jq .isDraft 2>/dev/null)" = false ]; then
    echo "$tag is released already." >&2
    exit 1
fi

git fetch --quiet origin main
main_version() {
    git show origin/main:core/Cargo.toml |
        python3 -c 'import sys, tomllib; print(tomllib.loads(sys.stdin.read())["workspace"]["package"]["version"])'
}

# The website shows the first line of the version's highlights under its number.
notes="docs/releases/$version.md"
line="$(git show "origin/main:$notes" 2>/dev/null | head -n 1)" || true
[[ "$line" =~ ^"New: "[^[:space:]] && ${#line} -le 160 ]] || {
    echo "$notes on main must start with \"New: \" and what changed, in one line of at most" >&2
    echo "160 characters: the website shows it under the version. Merge it, then run this again." >&2
    exit 1
}

if [ "$(main_version)" != "$version" ]; then
    say "Setting the version to $version"
    if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
        echo "Commit or stash the changes in this checkout first." >&2
        exit 1
    fi
    branch="release/$version"
    git switch --quiet -C "$branch" origin/main
    # Docker that this user can reach, not merely installed.
    if docker info >/dev/null 2>&1; then
        make release-version VERSION="$version"
    else
        # Machines without Docker build natively (scripts/velorbit.sh): the same steps.
        PATH="$HOME/.cargo/bin:$PATH"
        python3 scripts/release/version.py --set "$version"
        cargo update --quiet --manifest-path core/Cargo.toml --workspace
        cargo update --quiet --manifest-path core/fuzz/Cargo.toml --workspace
    fi
    git add --update -- .
    git commit --quiet -m "chore: Velorbit $version"
    git push --quiet --force-with-lease -u origin "$branch"
    if ! gh pr view "$branch" --json state --jq .state 2>/dev/null | grep -q OPEN; then
        gh pr create --head "$branch" --title "chore: Velorbit $version" \
            --body "Sets the version to $version for its release (\`scripts/release/release.sh\`)."
    fi
    # The repository deletes a merged branch itself: --delete-branch would then fail.
    gh pr merge "$branch" --squash --admin
    git switch --quiet --detach origin/main 2>/dev/null || true
    git branch --quiet -D "$branch" 2>/dev/null || true
    git fetch --quiet origin main
    [ "$(main_version)" = "$version" ] || {
        echo "main does not say $version after the merge." >&2
        exit 1
    }
fi
commit="$(git rev-parse origin/main)"

# The newest release run on main's commit, if any.
latest_run() {
    gh run list --workflow ci.yml --branch main --event workflow_dispatch --commit "$commit" \
        --limit 20 --json databaseId --jq '.[].databaseId' |
        while read -r id; do
            # A run without `release` skips the job that names the release.
            if gh api "repos/$repo/actions/runs/$id/jobs" \
                --jq '.jobs[] | select(.name == "Release version") | .conclusion' |
                grep -qvx skipped; then
                echo "$id"
                break
            fi
        done
}
run="$(latest_run)"
if [ -z "$run" ]; then
    say "Starting the release run on main ($commit)"
    gh workflow run ci.yml --ref main -f release=true
    for _ in $(seq 30); do
        sleep 5
        run="$(latest_run)"
        [ -n "$run" ] && break
    done
    [ -n "$run" ] || {
        echo "GitHub shows no release run for $commit yet; run this again shortly." >&2
        exit 1
    }
fi
say "Release run: https://github.com/$repo/actions/runs/$run"

# Failed jobs as "name<TAB>why", where why is "github" when GitHub could not run the job.
failed_jobs() {
    gh api --paginate "repos/$repo/actions/runs/$run/jobs" --jq '
        .jobs[] | select(.conclusion == "failure" or .conclusion == "timed_out"
                         or .conclusion == "cancelled")
        | [.name, (if ([.steps[]? | select(.conclusion == "failure")] | length) == 0
                   then "github" else "build" end), .check_run_url] | @tsv'
}

while :; do
    gh run watch "$run" --exit-status --interval 60 >/dev/null 2>&1 && break
    status="$(gh run view "$run" --json status --jq .status)"
    [ "$status" = completed ] || continue
    failed="$(failed_jobs)"
    [ -n "$failed" ] || break
    echo "$failed" | cut -f1,2 | sed 's/^/  failed: /'
    # Not `gh run view --json attempt`: not every gh has that field.
    attempt="$(gh api "repos/$repo/actions/runs/$run" --jq .run_attempt)"
    if echo "$failed" | cut -f2 | grep -qx build || [ "$attempt" -ge "$attempts" ]; then
        echo "The release stopped on a failed build or check; see the run above. Fix it on" >&2
        echo "main, then run this again." >&2
        exit 1
    fi
    say "GitHub could not run every job; running those again (attempt $((attempt + 1)))"
    gh run rerun "$run" --failed
    sleep 20
done

say "Checking the release"
read -r draft assets < <(gh release view "$tag" \
    --json isDraft,assets --jq '"\(.isDraft) \(.assets | length)"')
tagged="$(git ls-remote origin "refs/tags/$tag^{}" "refs/tags/$tag" | head -1 | cut -f1)"
problems=0
[ "$draft" = false ] || { echo "$tag is still a draft." >&2; problems=1; }
[ "$assets" = "$packages" ] || { echo "$tag has $assets files, not $packages." >&2; problems=1; }
[ "$tagged" = "$commit" ] || {
    echo "$tag is on $tagged, not the commit built ($commit)." >&2
    problems=1
}
[ "$problems" = 0 ] || exit 1
say "Released: https://github.com/$repo/releases/tag/$tag"
