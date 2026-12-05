# CI tiers

Every test runs in one of three tiers, and only there: on pull requests, at night
on a new commit on `main`, or when a release is built. Before you add a check to a
workflow, pick its tier from the table and make sure no other tier already runs it.

| Tier | Workflow | When | What it tests |
|---|---|---|---|
| Pull request | `ci.yml` (and `release-validation.yml`) | Every pull request; the required checks for a merge | Everything on Linux and Windows: Rust fmt, clippy and tests (Linux under coverage, Windows with the doctests), the WebAssembly checks and smoke test, the plugin guest, the .NET format, build, tests and coverage, generated code, versions, license notices, export smoke tests, the Steam Runtime template build, Markdown and the dependency audit |
| Nightly | `nightly.yml` | 07:23 UTC, only if `main` has a commit no nightly run has tested yet; by hand on any branch | macOS: Rust clippy and tests, .NET tests with the optimized native library, an ad-hoc signed test package launched. Also the benchmark time budgets, cargo-fuzz (optional, nothing waits on it) and the dependency audit of `main` |
| Release | `release.yml` | Each release run | Only the files it ships: the version checks, the templates' imports and resources, exports and replays with each release template (Windows and Linux must agree), the packaged editors launched, signatures |

## How the tiers fit together

- **A release never skips a tier.** The release commit passed the pull request
  tier on its way to `main`. The release's `nightly-check` job asks
  `tools/ci/nightly-status.sh` whether a nightly run passed on that commit; if not,
  the release runs `nightly.yml` itself, and `publish` waits for it.
- **The nightly tests a commit once.** A scheduled run on a commit that already had
  a nightly run stops after its first job. The `Nightly tests passed` job records
  the result; `nightly-status.sh` reads it, so keep its name.
- **Caches stay warm without running tests twice.** GitHub only lets a pull request
  restore caches saved on its own branch or on `main`, and drops caches unused for
  7 days. On the nights it runs, `nightly.yml` calls `ci.yml` with
  `warm-caches: true`: the jobs that use caches build what they build on a pull
  request and skip every test step.

## Checks that look alike but are not the same test

- The VC++ runtime check runs on a pull request against the CI build and in the
  release against the shipped binaries. The release builds with its own
  `RUSTFLAGS`, which replace `.cargo/config.toml`'s `+crt-static`.
- `tools/release/smoke-macos.sh` launches the nightly's ad-hoc test package and,
  in the release, the package that ships, with `--require-signature` when it is
  signed.
- The dependency audit runs on a pull request against the change and at night
  against `main`, to catch advisories published since the pull request.

## Running the nightly tests by hand

**Actions → Nightly → Run workflow**, or:

```bash
gh workflow run nightly.yml --ref main
```

A run by hand always tests, even a commit a nightly run already tested, and takes
an optional number of seconds of fuzzing per target (`-f seconds=60`). Run it on a
pull request's branch (`--ref <branch>`) for its macOS results and its
`Tractr-mac-test-*` packages before merging; a branch run neither warms the caches
nor files issues.

## Nightly failures

On `main`, the last job of a nightly run (`File nightly failures as issues`,
`tools/ci/nightly-issues.sh`) opens one GitHub issue per failing job, titled
`Nightly failure: <job>` and labelled `nightly-failure`, with links to the job's
log and the run. A job that fails again adds a comment to its open issue instead
of opening another, and once the job passes, its issue is closed with a comment.
Failures in the nightly tests a release runs are filed the same way. Optional jobs
count too: a cargo-fuzz crash opens an issue, and the crashing input is uploaded
to the run as `fuzz-<target>`.
