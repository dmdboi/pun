# Evaluation: PR #195 analysis result cache as our first fork delta

_Status: evaluation complete; port merged as fork PR [#1](https://github.com/dmdboi/pun/pull/1) (`feat/analyse-cache`, commit `f677b9b20`, merge commit `138cd4585`), 2026-12-15. Target upstream base: `e6502a5` (v0.4.12 + 4 commits). Prior art: `shipfastlabs/pun#195`, head `cca88d828929d6374fb52251885b95698e21222a`._

## What PR #195 is

- **Author / history:** opened by `jfatr` on 2026-11-28 (`feat/analyse-result-cache`), single commit `cca88d828` on base `cc18adacc` (2026-12-03). Closed unmerged by the maintainer on 2026-12-06.
- **Why upstream closed it:** not a correctness rejection. Maintainer comment: *"we need to be very careful regarding the amount of code we include… please consider releasing your code as an additional package."* Code size / maintenance scope.
- **Size:** 56 files, +3,908 / −261. New core modules: `crates/pun-analyse/src/{fingerprint.rs (659 lines), incremental.rs (738), io.rs (129)}`, `third_party/mago-codex/src/reads.rs (259)`, `metadata/recorded.rs (190)`, plus `crates/pun-cli/tests/analyse_cache.rs (782)` and unit tests. Adds `bincode` to `pun-analyse`.
- **Relevance now:** issue #24 is still open; #311 and #341 were closed as duplicates. On 2026-12-15 the maintainer called the smaller no-change proposal from #341 "a good fit for that thread", but the full per-file incremental version remains unmerged.

## Design summary

The PR follows PHPStan's result-cache model but adds fine-grained read tracking inside Mago:

1. **Record what each file's analysis reads** (`mago_codex::reads` + `metadata/recorded.rs`): class-likes, functions, constants and descendant sets looked up (found or not), source files/outlines read, and path reads (contents hash, directory listing, entry kind). A thread-local recording stack makes inactive recording almost free; whole-table iteration records `all`.
2. **Fingerprint symbols, not source positions** (`fingerprint.rs`): what the populated codebase knows about a class/function/constant, so a method-body edit changes only that file's own result; a signature/outline edit changes dependents that read it. Top-level declarations in a body use the full text.
3. **Shared memos replay their reads** (`ClassCache`, Larastan config types, view namespaces): a file reusing a memoized value inherits the dependencies of whoever computed it.
4. **One global fingerprint** covers shared Laravel/Mockery/`@internal`/config facts and the project/setup paths; if it changes, everything is analysed again.
5. **Fast path:** if every source file's stat/outline and every recorded path still match, reuse the entire result without building the codebase. `racy` entries (file changed during the run, or two different answers in one run) are rechecked next time; content hashes catch same-size/same-mtime rewrites.
6. **Cache key** (`ResultCache` in `pun-cli/src/analyse.rs`): Pun version, binary stat, `Debug` of the resolved config, requested paths, `PUN_IGNORE_PHP_CONSTRAINT`, and `ignoreErrors` file checks. Record format has its own magic (`PUNAC\0\0\x01`) and `Record::VERSION` (6); project records live at `<cache dir>/analyse/<hash(root)>.bin`.
7. **UX:** `--no-cache` / `PUN_NO_CACHE=1` disables it; `PUN_CACHE_STATS=1` prints `unchanged=… analysed=… reused=…`; corrupt caches are treated as empty; `pun check` passes its `--no-cache` flag through to the analysis pass.

## Author's reported results (context; our reproduction is below)

On a 6,805-file Laravel app (M-series Mac, rebased branch): `main` 8.96 s; first cached run 7.63 s (writes cache); `--no-cache` 7.05 s; unchanged re-run **0.26 s**; one method-body edit **1.99 s**; a widely used model signature change re-analyses ~1,200 users (~5.8 s). PHPStan result cache measured earlier at 1.36 s unchanged / 1.94 s one body edit.

Tests claimed: 26 integration scenarios in `analyse_cache.rs` comparing cached output to `--no-cache` (body/signature edits, missing/required files appearing, FIFO replacement, config kind changes, symlinked config, non-UTF-8 names, memoized Larastan config types, view namespaces added by a provider, `@phan-inherits`, fingerprints across processes, etc.), plus unit tests for fingerprint serializer, outline, racy marker and recorded reads. Author reported byte-identical `--no-cache` output against `main` on the test app across edit scenarios and full diff coverage.

## Porting cost onto current fork main (`e6502a5`)

- `main` advanced **151 commits** after PR base `cc18adacc`; 19 of the 56 PR files were also touched on `main`.
- `git cherry-pick cca88d828` auto-merged 49 files and conflicted in **7 files / 12 hunks**:
  - `crates/pun-analyse/src/larastan/app.rs` (2): main's Testbench/vendor-aware bootstrap kernel bindings and Testbench `.env` merge vs PR's `crate::io` reads.
  - `crates/pun-analyse/src/larastan/macros.rs` (2): main's vendor helper and PSR-0 provider discovery vs PR's recorded `crate::io` reads.
  - `crates/pun-analyse/src/larastan/stubs.rs` (2): main's `testbench::vendor` paths vs PR's recorded reads.
  - `crates/pun-analyse/src/larastan/views.rs` (2): main's Testbench providers + `config_namespaces` support vs PR's new read-recording `hints()`; resolved by keeping main's helpers and wrapping them in the PR's `crate::io` calls.
  - `crates/pun-analyse/tests/main.rs` (1): add both new test modules.
  - `third_party/mago-analyzer/PATCHES.md`, `third_party/mago-codex/PATCHES.md` (1 each): keep both upstream and PR notes.
- Resolution was mechanical: keep main's features (Testbench, PSR-0, config namespaces) and route their filesystem calls through the PR's `crate::io` so cache reads stay recorded. The resolved port compiles, passes the cache tests and matches base `--no-cache` output on Pinkary and Laravel Framework.
- Review follow-up: `crates/pun-analyse/src/larastan/testbench.rs` (added on main after the PR base) read `testbench.yaml`/package `composer.json` with `std::fs`; fixed to use `crate::io` so those reads invalidate the cache correctly. This was the only blocker found in review.

## Assessment

**Recommendation: reuse PR #195 as the base of our cache delta, with attribution, rather than redesigning from scratch.** It is well-scoped, directly targets the #1 warm-run gap, covers `pun analyse` and `pun check`, and has an unusually thorough correctness story. The maintainer's rejection was about code volume in upstream, which is exactly the constraint a fork removes. Credit `jfatr` in commit history/`FORK.md`; the PR was submitted to this MIT repository.

**Costs/risks to own in the fork:**

1. **Vendored Mago patches grow.** `reads.rs` + `recorded.rs` and the touch points in `mago-codex`/`mago-analyzer` add ~450+ lines inside `third_party/`. Upstream bumps Mago often; every bump must preserve/re-apply these patches. Keep PATCHES.md precise and budget bump time.
2. **Cache-key completeness.** `ResultCache` uses `Debug` of config + a short env list + binary stat. Before shipping we should audit all inputs that can change results (other env vars, PHP version, cache dir, cwd-relative paths, options, extensions) and add tests; `Debug` format changes cause safe misses but should be documented.
3. **Cache size / cleanup.** One uncompressed bincode record per project root under `<cache dir>/analyse/`; no eviction or size limit seen. Measure on Pinkary and Laravel Framework; decide if pruning or compression is needed for large monorepos/CI caches.
4. **Concurrency.** `cache::write` writes an owner-only temp sibling and renames it atomically, so concurrent runs cannot produce a torn record; last writer wins (a run with different inputs simply misses next time, it cannot read a corrupt mix). Corrupt/truncated records decode as empty. Low risk; worth a two-process test.
5. **Correctness drift from main.** 151 upstream commits landed since the PR base (rules, Larastan, Mago patches). Our resolved port is validated so far by the 26 cache integration tests, the `codebase_reads` unit tests, byte-identical output vs base/`--no-cache` on Pinkary and Laravel Framework, and Fork Nightly is green on `main` before this PR; after merging PR #1, dispatch Fork Nightly again so the full analyse suite runs with the cache code on `main`.
6. **Cold overhead.** Author measured ~8% first-run overhead on 6,805 files (7.63 s vs 7.05 s no-cache). Measure on our corpora; accept if warm wins dominate.

## Local verification results (2026-12-15)

Branch `feat/analyse-cache`, commit `f677b9b20` (after rebasing onto current fork main); PR: **https://github.com/dmdboi/pun/pull/1**. Final profiling binary built with Zig 0.15.2 (`cargo build --locked --profile profiling -p punphp`, 431 MB); preliminary binary built before the `testbench.rs` fix was discarded for timings.

### Build and tests

- PR branch builds cleanly on current main after resolving the 7 conflicts and fixing `testbench.rs` to record `testbench.yaml`/package `composer.json` reads through `crate::io` (review blocker).
- `cargo test --profile profiling --locked -p punphp --test analyse_cache -- --test-threads=4`: **26 passed, 0 failed** (12.32 s).
- `cargo test --profile profiling --locked -p punphp-analyse --test analyse codebase_reads -- --test-threads=4`: **2 passed, 0 failed** (1004 filtered out).
- GitHub CI on the fork: **Fork CI** on `main` passed (9m05s), **Fork Nightly** manual run passed all four jobs (lint, workspace tests, analyse tests, format parity) in 18m03s, **Fork CI** on PR #1 passed (7m08s).

### Cache evaluation (`fork/eval-cache.sh`, clean PASS)

Scratch copies of the benchmark work trees with symlinked `vendor/`; base = profiling build of fork main before PR #195, PR = final profiling build. All runs use `PUN_AGENT=0`, `NO_COLOR=1`, isolated `PUN_CACHE_DIR`; JSON output and exit code are compared byte-for-byte. Single runs (not medians); wall time includes process start, RSS is GNU time maxrss.

| Project | Scenario | Wall | Max RSS | Cache file | `PUN_CACHE_STATS` | Output vs `--no-cache` |
|---|---|---:|---:|---:|---|---|
| Pinkary (160 analysed files) | base `analyse --format=json` | 3.289 s | 1,025 MiB | – | n/a | baseline reference |
| Pinkary | PR `--no-cache` | 3.397 s | 1,021 MiB | 0 | none | matches base |
| Pinkary | PR first cached run | 3.935 s | 1,023 MiB | 2.55 MiB | `unchanged=false analysed=160 reused=0` | matches |
| Pinkary | PR unchanged re-run | **0.167 s** | **53 MiB** | 2.55 MiB | `unchanged=true analysed=0 reused=160` | matches |
| Pinkary | PR warm `pun check --test` | **0.186 s** | **65 MiB** | 2.55 MiB | `unchanged=true analysed=0 reused=160` | matches warm-up |
| Pinkary | PR single method-body edit | 3.704 s | 1,026 MiB | 2.55 MiB | `unchanged=false analysed=1 reused=159` | matches |
| Pinkary | PR `--no-cache` after same edit | 3.834 s | 1,026 MiB | 0 | none | comparison |
| Laravel Framework `src` (1,659 files) | base `analyse --format=json` | 8.620 s | 927 MiB | – | n/a | baseline reference |
| Laravel Framework | PR `--no-cache` | 8.714 s | 941 MiB | 0 | none | matches base |
| Laravel Framework | PR first cached run | 9.338 s | 952 MiB | 2.52 MiB | `unchanged=false analysed=1659 reused=0` | matches |
| Laravel Framework | PR unchanged re-run | **0.179 s** | **56 MiB** | 2.52 MiB | `unchanged=true analysed=0 reused=1659` | matches |
| Laravel Framework | PR warm `pun check --test` | **0.283 s** | **72 MiB** | 2.52 MiB | `unchanged=true analysed=0 reused=1659` | matches warm-up |
| Laravel Framework | PR single method-body edit | **2.826 s** | 906 MiB | 2.52 MiB | `unchanged=false analysed=2 reused=1657` | matches |
| Laravel Framework | PR `--no-cache` after same edit | 8.923 s | 931 MiB | 0 | none | comparison |

Interpretation:

- **Unchanged re-runs are ~20x faster on Pinkary and ~49x faster on Framework**, with memory falling from ~1 GB to ~55 MB. This is the pre-push-hook / repeated-check case and it turns our earlier warm-check loss (Pun 4.37 s vs PHP tools 6.19 s on Pinkary) into a large win (~0.19 s).
- **Warm `pun check --test` (format + lint + cached analysis) is 0.19 s on Pinkary and 0.28 s on Framework.** The format/lint result caches were already upstream; the cache now covers the analysis pass.
- **First cached runs cost ~7–16% more than `--no-cache`** (3.94 vs 3.40 s Pinkary; 9.34 vs 8.71 s Framework) to hash/record writes; acceptable for the hook win, worth stating in docs.
- **Single-body-edit runs are a mixed story.** Framework saves ~3.2x (2.83 vs 8.92 s) because re-analysing 2 files out of 1,659 is cheap; Pinkary saves only ~3% (3.70 vs 3.83 s) because fixed setup (~2.8 s) dominates a 160-file project. The cache is much stronger for "nothing changed" than for "one small edit" on small/medium repos. Further gains would come from reusing codebase/prelude setup across edits, not from this PR alone.
- **Correctness on real projects:** cached vs `--no-cache` output and exit matched in every scenario; PR `--no-cache` matched base output on both projects. Framework's edit re-analysed 2 files (the edited `src/Illuminate/Support/ProcessUtils.php` plus one dependent/racy file), which is conservative and valid.
- Cache size is ~2.5 MiB per project for these corpora (uncompressed bincode); no eviction yet.

### Review follow-up

A read-only review of the conflict resolution found and verified: all main features preserved and all 56 PR files accounted for; the `testbench.rs` recording gap was fixed in this branch; a pre-existing unrelated bug at `crates/pun-analyse/src/larastan/stubs.rs:28` (`is_dir(&stubs)` where the versioned `dir` was intended) was noticed and should be fixed separately, not folded into this cache PR.
