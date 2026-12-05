#!/usr/bin/env bash
# Files the failures of a nightly run (.github/workflows/nightly.yml) as GitHub issues
# (docs/dev/CI.md "Nightly failures").
#
#   tools/ci/nightly-issues.sh RUN_ID [JOB_PREFIX]
#
# One open issue per failing job, titled "Nightly failure: <job>" and labelled nightly-failure:
# a job that fails again gets a comment on its open issue, not a new one; an open issue whose
# job passes gets a comment and is closed. Jobs that were skipped (a commit already tested)
# change nothing. JOB_PREFIX limits it to the jobs whose names start with it: when the release
# calls the nightly workflow, its jobs are named "<the release's job> / <job>".
#
# Needs GH_TOKEN (actions: read, issues: write), GITHUB_REPOSITORY and GITHUB_SERVER_URL;
# TESTED_SHA names the commit tested (default GITHUB_SHA).
set -euo pipefail

run_id="${1:?usage: nightly-issues.sh RUN_ID [JOB_PREFIX]}"
prefix="${2:-}"
repo="${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"
server="${GITHUB_SERVER_URL:-https://github.com}"
sha="${TESTED_SHA:-${GITHUB_SHA:-unknown}}"
label=nightly-failure
run_url="$server/$repo/actions/runs/$run_id"

# Neither the summary job nor this one is a test of its own.
ignored='Nightly tests passed|File nightly failures as issues'

gh api -X POST "repos/$repo/labels" -f name="$label" -f color=d93f0b \
  -f description="A check of the nightly workflow failed" > /dev/null 2>&1 || true

# name<TAB>conclusion<TAB>url of every job of this run (attempt) that finished.
jobs="$(gh api "repos/$repo/actions/runs/$run_id/jobs?filter=latest&per_page=100" \
  --jq '.jobs[] | select(.conclusion != null) | [.name, .conclusion, .html_url] | @tsv')"

open_issues="$(gh api "repos/$repo/issues?labels=$label&state=open&per_page=100" \
  --jq '.[] | select(.pull_request == null) | [.number, .title] | @tsv')"

issue_for() {
  awk -F '\t' -v title="$1" '$2 == title { print $1; exit }' <<< "$open_issues"
}

failed=0
while IFS=$'\t' read -r name conclusion url; do
  [[ -n "$name" ]] || continue
  [[ "$name" == "$prefix"* ]] || continue
  short="${name#"$prefix"}"
  if [[ "$short" =~ ^($ignored)$ ]]; then continue; fi
  title="Nightly failure: $short"
  number="$(issue_for "$title")"
  case "$conclusion" in
    failure | timed_out)
      failed=$((failed + 1))
      body="The nightly job **$short** failed ($conclusion) on $sha.

- Job log: $url
- Run: $run_url

A failing cargo-fuzz job uploads its crashing input to the run as \`fuzz-<target>\`;
\`cargo +nightly fuzz run <target> <file>\` replays it. This issue closes itself when the job
passes again."
      if [[ -n "$number" ]]; then
        echo "Failed again: $short (#$number)"
        gh api -X POST "repos/$repo/issues/$number/comments" -f body="$body" > /dev/null
      else
        echo "Failed: $short (new issue)"
        gh api -X POST "repos/$repo/issues" -f title="$title" -f body="$body" -f "labels[]=$label" > /dev/null
      fi
      ;;
    success)
      if [[ -n "$number" ]]; then
        echo "Passed again: $short (closing #$number)"
        gh api -X POST "repos/$repo/issues/$number/comments" \
          -f body="**$short** passed in $run_url on $sha." > /dev/null
        gh api -X PATCH "repos/$repo/issues/$number" -f state=closed -f state_reason=completed > /dev/null
      fi
      ;;
  esac
done <<< "$jobs"

echo "$failed failing job(s) filed."
