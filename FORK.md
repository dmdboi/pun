# Fork notes: dmdboi/pun

This repository is a **tracking fork** of [shipfastlabs/pun](https://github.com/shipfastlabs/pun). It is not an official Pun release. Upstream is MIT-licensed; see [`LICENSE`](LICENSE), [`licenses/THIRD_PARTY_NOTICES.md`](licenses/THIRD_PARTY_NOTICES.md) and [`licenses/THIRD_PARTY_LICENSES.md`](licenses/THIRD_PARTY_LICENSES.md).

- **Fork:** https://github.com/dmdboi/pun (public)
- **Upstream base:** `v0.4.12` (`34c2f7fd2`), forked from upstream `main` at `e6502a5e2` on 2026-12-15
- **Remotes:** `origin` = `git@github.com:dmdboi/pun.git`; `upstream` = `https://github.com/shipfastlabs/pun.git` (push disabled)
- **Naming:** working name is "dmdboi/pun (Pun fork)". The CLI command (`pun`), config file (`pun.toml`) and environment variables (`PUN_*`) stay **compatible** with upstream. A product/brand name can change later at the distribution/package layer; we do not rename the engine early because it creates merge conflicts and breaks existing configs.

## Why this fork exists

Upstream is very active but effectively single-maintainer and slow to merge large external PRs (see the benchmark repo's `docs/fork-plan.md`, local path `/home/max/Projects/docs/fork-plan.md`, for the data and effort estimates). We need to own features upstream will not take on our timeline:

1. **Parity on our projects (main focus):** match current Pint/PHPStan/Larastan/Rector behavior and rules, including PHPStan `ignoreErrors`/baselines, `.dist` config discovery, and differential tests for the rules we enable. See [`fork/parity.md`](fork/parity.md).
2. **Analysis result cache** (warm/incremental `pun analyse`) — upstream closed the 56-file PR #195 for code-size reasons; ported as our first merged delta (PR #1).
3. **True single-pass `pun check`** and **lower peak memory**, gated by benchmarks and only after the parity gates.

Parity is the requirement that decides whether we can actually replace the PHP tools; cache, single-pass and memory work are secondary until the parity gates in `fork/parity.md` pass on our projects.

We still contribute small, isolated fixes upstream when practical, but our roadmap never blocks on upstream review.

## Compatibility contract

- Keep `pun` command names, `pun.toml` syntax, `PUN_*` environment variables and machine output/exit-code behavior compatible with upstream unless a change is documented in this file.
- Every intentional behavior difference from the tracked upstream version goes in the table below.
- Fork-only code lives in new modules/crates or behind flags where possible. New docs live under `fork/` so sync merges stay small.
- License and third-party notices stay intact; new files are MIT. Credited prior art (e.g. PR #195 by `jfatr`) is recorded in `fork/`.

## Differences from upstream

| Area | Status |
|---|---|
| Fork docs and README notice | Added in Phase 0 |
| CI workflows | Fork-specific `Fork CI` (fast push/PR) and `Fork Nightly` (scheduled Linux full suite); upstream CI, Coverage, Release and Docker workflows are kept for merge context but are not used on this fork |
| Local build notes | See `fork/build.md` (Zig-based build on a machine without system gcc) |
| Analysis cache | Port of upstream PR #195 merged as fork PR [#1](https://github.com/dmdboi/pun/pull/1) (`feat/analyse-cache`, commit `f677b9b20`, merge `138cd4585`): unchanged `analyse` ~0.17 s / warm `check` ~0.19–0.28 s on Pinkary and Laravel Framework, cached output byte-identical to `--no-cache`. Evaluation: `fork/pr-195-cache-evaluation.md`; reproduce with `fork/eval-cache.sh` |

## Syncing upstream

Upstream ships several releases per week and merges parity fixes in batches. Sync **weekly from stable tags** (or cherry-pick a specific fix when needed); do not merge daily `main` blindly.

```sh
git fetch upstream --tags
git switch -c upstream-sync/$(date +%Y-%m-%d) main
git merge --no-ff v0.4.X        # newest upstream tag, or upstream/main if a fix is needed
# Resolve conflicts, keeping our fork-only features; check FORK.md differences table.
cargo fmt --all --check
# Run fast checks and the differential/benchmark gates (see fork/build.md and the benchmark repo).
git push -u origin upstream-sync/$(date +%Y-%m-%d)
# Open a PR to dmdboi/pun main, let Fork CI pass, merge.
```

Rules:

- Our features stay in isolated commits/modules so sync conflicts are small.
- After merging, update the "Upstream base" line at the top of this file.
- If upstream's `context/` notes conflict, prefer upstream's version; our planning lives in this file and `fork/`.
- Upstream's `AGENTS.md` describes upstream's own direct-to-`main` workflow and says not to open PRs; for this fork, **this file governs**. Short-lived branches and PRs into `dmdboi/pun main` are allowed (Fork CI runs on PRs), but never push to `upstream`.
- Upstream workflows (`ci.yml`, `coverage.yml`, `publish-docker.yml`, `release.yml`) are kept as-is for reference/merge compatibility but are **disabled on this fork**. Our active workflows are `.github/workflows/fork-ci.yml` and `.github/workflows/fork-nightly.yml`.
- Upstream tags and fork tags can collide. Tag fork releases like `v0.4.13-dmdboi.1` (or another clearly fork-only suffix) and do not move/delete published tags.
- `upstream` push is set to `DISABLED`; never push branches or tags to `shipfastlabs/pun` from this clone. Use a separate branch and PR from `dmdboi`.

## CI on this fork

| Workflow | Trigger | What it runs |
|---|---|---|
| `Fork CI` (`.github/workflows/fork-ci.yml`) | push to `main`, PRs, manual | Fast Linux subset: rule-mapping/docs checks, `cargo fmt --check`, debug build of `punphp`, CLI smoke test |
| `Fork Nightly` (`.github/workflows/fork-nightly.yml`) | daily 03:17 UTC, manual | Linux full suite: clippy, upstream-style tests/exclusions with oracles and corpus, `punphp-analyse` tests, format parity harness |

Before merging a non-trivial change, dispatch Fork Nightly (`gh workflow run "Fork Nightly" --repo dmdboi/pun --ref main`) or wait for the scheduled result; one dispatch runs all four nightly jobs (lint, workspace tests, analyse tests, format parity). Upstream macOS/fuzz/setup-action jobs are not enabled on the fork yet.

## Releases and distribution

No fork release has been cut yet. Upstream release tooling (`cargo-dist`, Composer shim, installer, Docker workflow, GitHub Action) hardcodes `shipfastlabs/pun`; until we add fork release wiring, use local builds or CI-run builds. When we cut releases, keep upstream license/notices and do not publish to upstream's Packagist package or domains.
