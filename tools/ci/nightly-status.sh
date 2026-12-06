#!/usr/bin/env bash
# Whether the nightly tests (.github/workflows/nightly.yml) already ran on a commit
# (docs/dev/CI.md).
#
#   tools/ci/nightly-status.sh SHA   prints "passed", "failed" or "none"
#
# A nightly run tests a commit only once: a scheduled run on a commit that already had one skips
# its tests, and its "Nightly tests passed" job is then skipped. So the answer comes from that
# job, not from the run's conclusion. "passed" wins over "failed" (a later manual run fixed a
# flaky one). The release workflow runs the nightly tests itself unless this prints "passed".
#
# Needs GH_TOKEN (with actions: read) and GITHUB_REPOSITORY.
set -euo pipefail

sha="${1:?usage: nightly-status.sh SHA}"
repo="${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"

# No answer (say, before nightly.yml is on the default branch) counts as "none": the tests then
# run rather than being skipped.
if ! runs="$(gh api "repos/$repo/actions/workflows/nightly.yml/runs?head_sha=$sha&status=completed&per_page=100" \
  --jq '.workflow_runs[].id')"; then
  echo "::warning::Could not list the nightly runs of $sha; treating it as untested." >&2
  runs=""
fi

status=none
for run in $runs; do
  conclusion="$(gh api "repos/$repo/actions/runs/$run/jobs?filter=latest&per_page=100" \
    --jq '[.jobs[] | select(.name == "Nightly tests passed") | .conclusion] | first // ""')"
  case "$conclusion" in
    success) status=passed; break ;;
    failure) status=failed ;;
  esac
done
echo "$status"
