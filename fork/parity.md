# Parity plan: match the tools we replace before adding more features

_Working focus as of 2026-12-15. Parity is the gating requirement for replacing Pint, Rector and PHPStan/Larastan. Performance, cache and single-pass work stay useful but secondary until the parity gates below are met on our projects._

## What "parity" means for each tool

| Surface | Reference tool (current oracle pin → latest stable) | "Same" means | Current evidence on our corpora | Main gaps to close |
|---|---|---|---|---|
| **Format** | Laravel Pint 1.32.4 / PHP-CS-Fixer 3.95.33 (fork oracle still pins 1.32.1 / 3.95.25) | Byte-identical output for the same preset, rules, options, PHP version and indentation/line endings; same files flagged; Blade formatting parity (Prettier path or native opt-in) | Strong: upstream scoreboard 0 diffs across 9,193 corpus files; our runs flagged the same 22 files on Laravel Framework and both clean on Pinkary. | Re-verify against current PHP-CS-Fixer/Pint versions; keep format-parity job in Fork Nightly; decide Blade scope. |
| **Lint / refactoring** | Rector (oracle pins rector/rector 2.9.2 + driftingly/rector-laravel 2.7.3 + pest-plugin-rector 5.x-dev; latest stable is 2.9.6, which bundles Laravel/PHPUnit/Pest and conflicts with standalone rector-laravel) | Same enabled rules, sets, configured options, skips and path selection; same diagnostics; after fixes + formatter, same source bytes as Rector + Pint; unsupported sets explicitly reported, never silently dropped | Broad rule map (834/835 lint rules) but real output differs: Pinkary Rector 2.9.4 changed 3 files, Pun flagged 2 (only 1 overlapped); Laravel Framework Rector 2.6.3 changed 8 files, Pun flagged 17; upstream's last snapshot: 5,427 `(file, rule)` pairs agree, 336 Rector-only, 146 Pun-only | Retarget oracle to a current Rector baseline (incl. bundled Laravel/PHPUnit/Pest packaging); build per-rule diff report; fix enabled-set residuals; add regression tests for every fixed case. |
| **Analyse** | PHPStan 2.4.0 + Larastan 3.16.0 + strict-rules 2.1.3 + deprecation-rules 2.0.7 (fork oracle still pins PHPStan 2.3.5 / Larastan 3.14.0) | Same diagnostics as PHPStan+Larastan for the project's enabled rules/levels: `(file, line, identifier)`, message, count, exit code; same level presets/switches; same ignore semantics (`ignoreErrors`, inline `@phpstan-ignore`, unmatched ignores, baselines); same codebase inputs (paths, scanFiles, bootstrapFiles, stubs); supported extensions listed explicitly | Weakest area. Pinkary: Pun 7 errors vs PHPStan 15 (all 7 valid, 8 missed, no false positives); Laravel Framework `types` at level max: PHPStan 0 errors vs Pun 286 (274 `phpstan.type`); Framework `src`: 402 vs 4 because `pun migrate` does not carry `ignoreErrors` | Config parity first (`ignoreErrors`, PHPStan baselines, `.dist` discovery, parameters, custom rule selection); then false positives/negatives by identifier and frequency (start `phpstan.type` in Framework `types`, the 8 missed Pinkary errors); decide support policy for arbitrary PHPStan extensions/custom rules. |
| **Config migration & UX** | `pun migrate` / compatibility readers against pint.json / phpstan.neon(.dist) / rector.php / composer.lock | Zero silent drops and no cross-tool scope leaks: each tool's converted settings and path scope match upstream or are named as unsupported; rule IDs map back to upstream names; exit codes and machine formats match where documented | `pun migrate` converts all three configs when vendor is installed (including Larastan/Carbon includes, level 5, platform `ignoreErrors`, Rector levels/paths) and warns on unsupported items; it still misses `.dist` auto-detection (Framework) and turns Pint `exclude` into shared `[files] exclude`, hiding files from lint that Rector still checks | Add `.dist`/`--configuration` support; fix per-command path scopes; add direct readers for existing configs; cover PHPStan parameters and Rector set/package variants; test migrated configs against the real tools. |

## Version policy (decided)

Use **two baselines**, not one:

1. **Latest-stable baseline (general v1 target):** Pin the current latest stable set for fork releases and broad support — Pint 1.32.4 / PHP-CS-Fixer 3.95.33, PHPStan 2.4.0, Larastan 3.16.0, strict-rules 2.1.3, deprecation-rules 2.0.7, Rector 2.9.6 (with its bundled Laravel/PHPUnit/Pest rules). Remove the older upstream oracle pins (Pint 1.32.1, PHP-CS-Fixer 3.95.25, PHPStan 2.3.5, Larastan 3.14.0, Rector 2.9.2) and bump deliberately with before/after parity reports.
2. **Project-lock baselines (acceptance for internal apps):** Each internal Laravel app is verified against the exact tool versions in its own `composer.lock`, not against the latest baseline. The two private internal apps currently on our bench pin Pint 1.32.1–1.32.3, PHPStan 2.3.5–2.3.7, Larastan 3.14.0–3.15.0 and Rector 2.8.4–2.9.2. Their reports stay out of this public repo; aggregate findings are tracked locally.

This means the oracle tooling must be **version-selectable per corpus** rather than one global install. Version-gated rules and set behavior follow the selected baseline for that project.

Known blocker: one internal app declares PHP `^8.2`, while Pun currently requires PHP 8.3+ and needs `PUN_IGNORE_PHP_CONSTRAINT=1` for tests. Either that app's actual runtime/constraint is raised to 8.3+ or the fork has to lower Pun's floor (a separate, larger piece of work).

## Existing tool config files vs `pun.toml`

**Recommendation: treat the existing tool config files as first-class compatibility inputs, while keeping `pun.toml` as the native unified config for new features.**

Why:

- Unifying three configs changes semantics when tools have different scopes. Observed in the internal apps: `pun migrate` turns Pint's top-level `exclude` (`database/migrations`, …) into shared `[files] exclude`, so `pun lint` skips those files while Rector's own `withPaths()` lints them and changes 10 migration files. A unified config must preserve per-command path scopes, or it silently hides findings.
- Parity tests are only trustworthy if both sides receive the same inputs. Feeding Pint `pint.json`, Rector `rector.php` and PHPStan `phpstan.neon(.dist)` (including includes/parameters/ignore settings) is the cleanest oracle; migrated config becomes an additional thing to test.
- Teams can adopt one command at a time and switch back without maintaining two config sources; `pun migrate` becomes optional rather than a risky prerequisite.

How to do it without pretending PHP configs are static:

1. **Format:** read `pint.json` directly (JSON; presets, `exclude`/`notPath`/`notName`, rules/options). `.php-cs-fixer.php` is executable PHP — evaluate the common builder subset statically, or explicitly require `pun migrate`/PHP for dynamic configs.
2. **Analyse:** read `phpstan.neon` / `phpstan.neon.dist` (and `includes`, `parameters`, `ignoreErrors`, baselines, `scanFiles`/`scanDirectories`, `bootstrapFiles`, levels) directly; it is static NEON. PHPStan service definitions/custom rule extensions are PHP code — list them as unsupported unless built in.
3. **Lint:** `rector.php` is executable PHP. Support a static evaluator for the common `RectorConfig::configure()` builder chains (`withPaths`, `withSets`, `withPreparedSets`, `withPhpSets`, `withRules`, `withConfiguredRule`, `withSkip`, `with*Level`, `withImportNames`, …), and fail loudly on dynamic constructs (closures calling arbitrary code, conditionals on runtime state). A PHP-backed migration fallback is acceptable for `pun migrate`, not for the static binary's normal run path.
4. **Per-command compatibility mode:** e.g. `pun format --config pint.json`, `pun lint --config rector.php`, `pun analyse --config phpstan.neon`, or automatic discovery when `pun.toml` is absent. If both exist, explicit flag wins; document precedence. `pun.toml` stays the unified native config for new features and cross-command settings.
5. **Migration remains:** `pun migrate` still writes `pun.toml`, now preserving per-command scopes and reporting every unsupported item. Parity tests run both with original configs and with migrated config to catch conversion bugs like the Pint-exclude leak.

## Order of work

1. **P0 — Parity baseline and harness (now):** update oracle tooling to the latest-stable baseline, make oracle versions selectable per corpus, and add per-project lock baselines for the two private internal apps. Build a repeatable per-rule/identifier differential report over Pinkary-latest, Laravel Framework, upstream fixtures/corpus and the internal apps. Private-app reports stay local.
2. **P0.5 — Config scope compatibility:** fix per-command path/exclude scopes in `pun migrate` (Pint excludes must not hide files from lint/analysis), then add direct readers for existing config files as above. Start with `pint.json` and `phpstan.neon(.dist)`; static-evaluate the Rector builder subset. Each reader lands with parity tests against the real tool.
3. **P1 — Config/ignore parity:** `ignoreErrors`, `.dist`/alternate config discovery, inline ignores/unmatched-ignore behavior, baselines, scan/bootstrap paths, PHPStan parameters that affect our rules.
4. **P2 — Analysis parity:** eliminate false positives first (Framework `types`: 286 → 0; internal apps: zero false positives on gated rules), then false negatives (Pinkary: 8 missing errors; internal app: 17 PHPStan-only errors; then wider recall); lock each fixed case in fixtures and differential tests.
5. **P3 — Lint/Rector parity:** per-rule agreement on each project's enabled sets (Pinkary and Laravel Framework first, then internal apps), including what Pun lints that Rector does not (e.g. internal app currently has 5 extra `no-redundant-nullsafe` findings vs Rector); fix rule/set/option/selection gaps and add fixtures.
6. **P4 — Format regression parity:** byte-parity harness in Fork Nightly, including format-fix byte comparison on internal apps where both flag the same files; bump to current Pint/PHP-CS-Fixer and resolve diffs.
7. **Later:** expand analysis-cache tests from review (check integration, key completeness, concurrency, symlinked roots), then single-pass `check` and memory work. Do not spend engineering time on those optimizations while parity gates are red.

## Parity gates (proposed, to refine with the pilot)

- **Format:** 0 byte differences from the pinned Pint/PHP-CS-Fixer baseline on our corpus + fuzz seeds.
- **Lint:** ≥98–99% `(file, rule)` agreement on enabled rules across our corpora; every unexplained diff is either fixed or listed as a documented unsupported/mismatch with a test; `format(lint --fix)` equals `format(rector)` on fixtures and corpora.
- **Analyse:** ≥95–98% agreement by `(file, line, identifier)` on our projects' enabled rules/levels, with zero known false positives on gated rules; config/ignore behavior matches PHPStan; every remaining mismatch is tracked with a regression fixture.
- **Config:** `pun migrate` reports zero silent drops on our projects; converted config reproduces the reference tools' behavior on the gated rules.
- **CI:** parity reports run on every non-trivial PR and nightly; a change that lowers agreement must be explicit and justified.

## Immediate next steps

1. Update oracle scripts/lock files to the latest-stable baseline and make version selection per corpus; record the two internal-app lock baselines locally.
2. Build the per-rule/identifier differential report on Pinkary-latest, Laravel Framework and the internal apps (format file sets + fixed bytes, lint changed files/rules + after-format diffs, analysis by `(file, line, identifier)`).
3. Fix the config-scope leak first (Pint exclude → format-only; Rector paths → lint-only), then add direct readers for `pint.json`, `phpstan.neon(.dist)` and the static Rector builder subset.
4. Fix the largest gaps: Framework `types` and internal-app analysis false positives; the 17 missing internal-app analysis errors; internal-app lint extras (`no-redundant-nullsafe`) and missing migration lint changes; then Pint byte parity on flagged internal files.

## Open questions

- Are arbitrary PHPStan extensions/custom rules in scope for v1, or do we explicitly support the four built-ins (Carbon, Mockery, disallowed-calls, type-coverage) and treat others as unsupported with a clear warning?
- One internal app declares PHP `^8.2`; do we raise that app's constraint/runtime to 8.3+, or fund lowering Pun's PHP floor?
- Do we gate on exact messages/locations or only `(file, line, identifier)` + behavior? (Recommend exact where cheap; identifier-level as the contractual gate, messages as best-effort with snapshots.)
