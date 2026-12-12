<?php

declare(strict_types=1);

namespace TypeAliasDescription;

/**
 * @phpstan-type Node array{string, string, list<string>}
 *
 * Shell patterns: `*`, `?` and `[...]`.
 */
final class BlankLineThenProse
{
    /** @param Node $node */
    public function kind(array $node): string
    {
        return $node[0];
    }
}

/**
 * @phpstan-type Node array{string,
 *   string, list<string>}
 * Shell patterns.
 */
final class MultiLineTypeThenProse
{
    /** @param Node $node */
    public function kind(array $node): string
    {
        return $node[0];
    }
}

/**
 * @psalm-type Node = array{string, string, list<string>}
 *
 * Shell patterns.
 */
final class PsalmAliasThenProse
{
    /** @param Node $node */
    public function kind(array $node): string
    {
        return $node[0];
    }
}

/**
 * @phpstan-type Node array{string, string, list<string>} Shell patterns.
 */
final class ProseOnTheTypeLine
{
    /** @param Node $node */
    public function count(array $node): int
    {
        return count($node);
    }
}
