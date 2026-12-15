# Evaluation: PR #195 analysis result cache as our first fork delta

_Status: evaluation in progress (Phase 0), 2026-12-15. Target upstream base: `e6502a5` (v0.4.12 + 4 commits). Prior art: `shipfastlabs/pun#195`, head `cca88d828929d6374fb52251885b95698e21222a`._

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

## Author's reported results (not yet reproduced here)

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
- Resolution was mechanical: keep main's features (Testbench, PSR-0, config namespaces) and route their filesystem calls through the PR's `crate::io` so cache reads stay recorded. Working tree resolved locally; compile/test/benchmark results pending.

## Assessment

**Recommendation: reuse PR #195 as the base of our cache delta, with attribution, rather than redesigning from scratch.** It is well-scoped, directly targets the #1 warm-run gap, covers `pun analyse` and `pun check`, and has an unusually thorough correctness story. The maintainer's rejection was about code volume in upstream, which is exactly the constraint a fork removes. Credit `jfatr` in commit history/`FORK.md`; the PR was submitted to this MIT repository.

**Costs/risks to own in the fork:**

1. **Vendored Mago patches grow.** `reads.rs` + `recorded.rs` and the touch points in `mago-codex`/`mago-analyzer` add ~450+ lines inside `third_party/`. Upstream bumps Mago often; every bump must preserve/re-apply these patches. Keep PATCHES.md precise and budget bump time.
2. **Cache-key completeness.** `ResultCache` uses `Debug` of config + a short env list + binary stat. Before shipping we should audit all inputs that can change results (other env vars, PHP version, cache dir, cwd-relative paths, options, extensions) and add tests; `Debug` format changes cause safe misses but should be documented.
3. **Cache size / cleanup.** One uncompressed bincode record per project root under `<cache dir>/analyse/`; no eviction or size limit seen. Measure on Pinkary and Laravel Framework; decide if pruning or compression is needed for large monorepos/CI caches.
4. **Concurrency.** Multiple `pun analyse` processes on one project can race writing the record. `cache::write` uses the existing cache writer; verify atomic replace and corruption fallback (the unreadable-cache test covers read side). If writes are not atomic, wrap tempfile+rename.
5. **Correctness drift from main.** 151 upstream commits landed since the PR base (rules, Larastan, Mago patches). Our resolved port must be re-validated with the full `punphp-analyse` suite, the new `analyse_cache` suite, and a cached-vs-`--no-cache` differential run on Pinkary/Laravel Framework before merging to fork `main`.
6. **Cold overhead.** Author measured ~8% first-run overhead on 6,805 files (7.63 s vs 7.05 s no-cache). Measure on our corpora; accept if warm wins dominate.

## Local verification results

_Pending: build, tests, benchmark table (base v0.4.12-main vs PR no-cache vs PR cache-cold/cache-warm/single edit, Pinkary + Laravel Framework, cache size)._
