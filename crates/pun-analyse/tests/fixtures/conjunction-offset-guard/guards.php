<?php

declare(strict_types=1);

namespace OffsetGuard;

final class Delimiter
{
    // `$spec[1] !== '1'` leaves `string` as it was, so leaving the early return keeps `$hex` a bool.
    public function offsetGuard(string $spec): string
    {
        $hex = $spec[1] === 'x';

        if (! $hex && ! ctype_digit($spec[1])) {
            throw new \InvalidArgumentException('invalid');
        }

        $digits = substr($spec, $hex ? 2 : 1);

        return $hex ? $digits : 'octal';
    }

    /** @param array<int, string> $spec */
    public function arrayOffsetGuard(array $spec, bool $hex): string
    {
        if (! $hex && $spec[1] !== '1') {
            return '';
        }

        if ($hex) {
            return 'hex';
        }

        return $hex ? 'a' : 'b';
    }

    // Negative control: `$s === null` narrows `?string`, so a null `$s` after the early return proves `$hex`.
    public function narrowingGuard(?string $s, bool $hex): string
    {
        if (! $hex && $s === null) {
            return '';
        }

        if ($s === null) {
            \PHPStan\dumpType($hex);
        }

        return '';
    }
}
