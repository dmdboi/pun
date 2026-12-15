# Parity plan: match the tools we replace before adding more features

_Working focus as of 2026-12-15. Parity is the gating requirement for replacing Pint, Rector and PHPStan/Larastan. Performance, cache and single-pass work stay useful but secondary until the parity gates below are met on our projects._

## What "parity" means for each tool

| Surface | Reference tool (current oracle pin → latest stable) | "Same" means | Current evidence on our corpora | Main gaps to close |
|---|---|---|---|---|
| **Format** | Laravel Pint 1.32.4 / PHP-CS-Fixer 3.95.33 (fork oracle still pins 1.32.1 / 3.95.25) | Byte-identical output for the same preset, rules, options, PHP version and indentation/line endings; same files flagged; Blade formatting parity (Prettier path or native opt-in) | Strong: upstream scoreboard 0 diffs across 9,193 corpus files; our runs flagged the same 22 files on Laravel Framework and both clean on Pinkary. | Re-verify against current PHP-CS-Fixer/Pint versions; keep format-parity job in Fork Nightly; decide Blade scope. |
| **Lint / refactoring** | Rector (oracle pins rector/rector 2.9.2 + driftingly/rector-laravel 2.7.3 + pest-plugin-rector 5.x-dev; latest stable is 2.9.6, which bundles Laravel/PHPUnit/Pest and conflicts with standalone rector-laravel) | Same enabled rules, sets, configured options, skips and path selection; same diagnostics; after fixes + formatter, same source bytes as Rector + Pint; unsupported sets explicitly reported, never silently dropped | Broad rule map (834/835 lint rules) but real output differs: Pinkary Rector 2.9.4 changed 3 files, Pun flagged 2 (only 1 overlapped); Laravel Framework Rector 2.6.3 changed 8 files, Pun flagged 17; upstream's last snapshot: 5,427 `(file, rule)` pairs agree, 336 Rector-only, 146 Pun-only | Retarget oracle to a current Rector baseline (incl. bundled Laravel/PHPUnit/Pest packaging); build per-rule diff report; fix enabled-set residuals; add regression tests for every fixed case. |
| **Analyse** | PHPStan 2.4.0 + Larastan 3.16.0 + strict-rules 2.1.3 + deprecation-rules 2.0.7 (fork oracle still pins PHPStan 2.3.5 / Larastan 3.14.0) | Same diagnostics as PHPStan+Larastan for the project's enabled rules/levels: `(file, line, identifier)`, message, count, exit code; same level presets/switches; same ignore semantics (`ignoreErrors`, inline `@phpstan-ignore`, unmatched ignores, baselines); same codebase inputs (paths, scanFiles, bootstrapFiles, stubs); supported extensions listed explicitly | Weakest area. Pinkary: Pun 7 errors vs PHPStan 15 (all 7 valid, 8 missed, no false positives); Laravel Framework `types` at level max: PHPStan 0 errors vs Pun 286 (274 `phpstan.type`); Framework `src`: 402 vs 4 because `pun migrate` does not carry `ignoreErrors` | Config parity first (`ignoreErrors`, PHPStan baselines, `.dist` discovery, parameters, custom rule selection); then false positives/negatives by identifier and frequency (start `phpstan.type` in Framework `types`, the 8 missed Pinkary errors); decide support policy for arbitrary PHPStan extensions/custom rules. |
| **Config migration & UX** | `pun migrate` against pint.json / phpstan.neon(.dist) / rector.php / composer.lock | Zero silent drops: converted settings match upstream or are named as unsupported with an actionable message; rule IDs map back to upstream names; exit codes and machine formats match where documented | `pun migrate` converts Pint, Rector and base PHPStan config; it did not auto-detect `phpstan.src.neon.dist`/`phpstan.types.neon.dist`, does not carry `ignoreErrors`, and warns on unsupported items | Add `.dist`/`--configuration` support, `ignoreErrors` migration, coverage of PHPStan parameters and Rector set/package variants; test migrated configs against the real tools. |

## Version policy (decision needed)

Parity against a moving target is undefined. Two coherent choices:

1. **Pinned latest-stable baseline (recommended for v1):** fix the reference set for a fork release (e.g. Pint 1.32.4 / PHP-CS-Fixer 3.95.33, PHPStan 2.4.0, Larastan 3.16.0, Rector 2.9.6 with bundled Laravel/PHPUnit/Pest), make all parity tests compare against those exact versions, and bump deliberately (e.g. monthly/quarterly) with a parity report before/after. Version-gated rules then follow the reference baseline's PHP/Rector version sets.
2. **Match each project's composer.lock versions:** more faithful for projects that cannot upgrade, but multiplies oracle matrices and requires per-version rule/set behavior. Treat this as a later feature, not v1.

For PHP 8.3+ Laravel projects, option 1 is the practical target; option 2 can be added for specific projects if they are pinned to older tools.

## Order of work

1. **P0 — Parity baseline and harness (now):** retarget oracle pins to the chosen baseline; make a repeatable differential report over Pinkary-latest, Laravel Framework, upstream fixtures/corpus, and later one internal Laravel app. Report is per rule/identifier, not just totals.
2. **P1 — Config/ignore parity:** `ignoreErrors`, `.dist`/alternate config discovery, inline ignores/unmatched-ignore behavior, baselines, scan/bootstrap paths, PHPStan parameters that affect our rules. Without this, analysis error counts cannot be compared or replaced.
3. **P2 — Analysis parity:** eliminate false positives first (Framework `types`: 286 → 0 on PHPStan level max), then false negatives (Pinkary: 8 missing errors, then recall on Laravel Framework and internal apps); lock each fixed case in upstream-style fixtures and differential tests.
4. **P3 — Lint/Rector parity:** per-rule agreement on the sets our projects enable (Pinkary first, then Framework, then internal), including what Pun lints that Rector does not; fix rule/set/option/selection gaps and add fixtures.
5. **P4 — Format regression parity:** keep the byte-parity harness in Fork Nightly; bump to current Pint/PHP-CS-Fixer and resolve any diffs.
6. **Later:** expand analysis-cache tests from review (check integration, key completeness, concurrency, symlinked roots), then single-pass `check` and memory work. Do not spend engineering time on those optimizations while parity gates are red.

## Parity gates (proposed, to refine with the pilot)

- **Format:** 0 byte differences from the pinned Pint/PHP-CS-Fixer baseline on our corpus + fuzz seeds.
- **Lint:** ≥98–99% `(file, rule)` agreement on enabled rules across our corpora; every unexplained diff is either fixed or listed as a documented unsupported/mismatch with a test; `format(lint --fix)` equals `format(rector)` on fixtures and corpora.
- **Analyse:** ≥95–98% agreement by `(file, line, identifier)` on our projects' enabled rules/levels, with zero known false positives on gated rules; config/ignore behavior matches PHPStan; every remaining mismatch is tracked with a regression fixture.
- **Config:** `pun migrate` reports zero silent drops on our projects; converted config reproduces the reference tools' behavior on the gated rules.
- **CI:** parity reports run on every non-trivial PR and nightly; a change that lowers agreement must be explicit and justified.

## Immediate next steps

1. Choose the baseline (latest-stable pinned set above vs project-lock matching) and record it in this file.
2. Update the oracle scripts/lock files to that baseline (Pint/PHP-CS-Fixer, PHPStan/Larastan, Rector ecosystem, including Rector 2.9.6's bundled Laravel/PHPUnit/Pest packaging).
3. Run the differential harness on Pinkary-latest and Laravel Framework; publish the first per-rule/identifier gap report under `fork/parity/`.
4. Start with config/ignore parity, then the largest analysis gap classes; open focused PRs with a before/after gap count and fixture coverage.

## Open questions

- Baseline policy: pinned latest-stable (recommended) or match each project's installed versions?
- Are arbitrary PHPStan extensions/custom rules in scope for v1, or do we explicitly support the four built-ins (Carbon, Mockery, disallowed-calls, type-coverage) and treat others as unsupported with a clear migrate warning?
- Which internal Laravel app is the third corpus, and is PHP 8.3+ always acceptable there?
- Do we gate on exact messages/locations or only `(file, line, identifier)` + behavior? (Recommend exact where cheap; identifier-level as the contractual gate, messages as best-effort with snapshots.)
