# Mago PHPDoc syntax 1.66.2: maintained patch

## Source

The library source and normalized manifest come from the published `mago-phpdoc-syntax` 1.66.2
package (checksum `71587054c39ce0fffc13e4564c9e987c7aa88b25be1803ea9f0474c11d6b5bdd`). Its
`.cargo_vcs_info.json` identifies upstream revision
[`08eaa50e`](https://github.com/carthage-software/mago/tree/08eaa50e7d0eb3432b49423aaf21840e40ee84db/crates/phpdoc-syntax).
Both license files come from that revision. Registry bookkeeping, the package lockfile, and
external tests are omitted, along with their manifest targets. The `indoc` development dependency
remains because the upstream lexer unit tests use it. Sibling Mago dependencies stay pinned to
`=1.66.2`. The root manifest patches this crate and excludes it from Pun's workspace members.

## Superseded by upstream 1.62.0

- "Quoted shape-key source tokens": upstream's `ShapeKey::String::raw` holds the quoted token, or the value itself
  for a bare key. mago-codex's `ttype/builder.rs` tells them apart by the leading quote.

## Mago 1.61.0 changes rejected for PHPStan parity

- `parser/internal/type/keyword.rs`: upstream 1.61 reads `decimal-int-string` as the `numeric-string` keyword and
  `non-decimal-int-string` as the `string` keyword. PHPStan keeps both as their own accessories
  (`AccessoryDecimalIntegerStringType` and its inverse), so `@param decimal-int-string $s` dumps as
  `decimal-int-string`, not `numeric-string`. The two lookups are removed, as in 1.57.0. The names stay type
  references, and codex's `builder.rs` builds `TString::decimal_integer()` from them (see codex PATCHES.md
  "Decimal-integer string accessories"). `tests/decimal_string_producers.rs` and `tests/refined_isset_keys.rs` check
  this, as does the `levels` case `NonexistentOffsetInArrayDimFetchRuleTest::testUnsealedArrayShapes`.

## Superseded by upstream 1.66.x

- "A by-reference callable parameter without a name": upstream's `parser/internal/type/composite.rs` now ends the
  type at an `&` followed by `)`, `,` or `=`, so `\Closure(string, ?array<string, mixed>&=): bool` takes its second
  argument by reference without Pun's patch. The file is upstream's.
  `crates/pun-analyse/tests/closure_by_ref_parameters.rs` still covers it against PHPStan 2.3.5 (shipfastlabs/pun#265).
