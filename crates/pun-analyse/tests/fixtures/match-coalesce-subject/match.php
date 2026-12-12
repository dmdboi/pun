<?php

declare(strict_types=1);

namespace MatchCoalesce;

final class Debug
{
    // An arm other than the coalesce default proves the left side is set, so `$address` is the shape.
    /** @param array{type: string, n: int}|null $address */
    public function address(?array $address): string
    {
        return match ($address['type'] ?? '') {
            '' => '',
            'num' => (string) $address['n'],
            default => '$',
        };
    }

    // Negative control: the default's own arm may hold for a null `$address`.
    /** @param array{type: string, n: int}|null $address */
    public function defaultArm(?array $address): string
    {
        return match ($address['type'] ?? '') {
            '' => (string) $address['n'],
            default => '$',
        };
    }
}
