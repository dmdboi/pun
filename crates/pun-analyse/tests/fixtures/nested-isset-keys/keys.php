<?php

declare(strict_types=1);

namespace NestedIssetKeys;

final class Widths
{
    private const array WIDTHS = [
        'd' => [1 => 4, 2 => 6],
        'x' => [1 => 2, 2 => 4],
    ];

    public function fromPattern(string $types): ?int
    {
        if (preg_match('/([acdx])(\d*)/', $types, $m) !== 1) {
            return null;
        }

        $type = $m[1];
        $size = (int) $m[2];

        if (! isset(self::WIDTHS[$type][$size])) {
            return null;
        }

        \PHPStan\dumpType($type);

        return self::WIDTHS[$type][$size];
    }

    /** @param 'a'|'d'|'x' $type */
    public function inner(string $type, int $size): ?int
    {
        if (isset(self::WIDTHS[$type][$size])) {
            \PHPStan\dumpType($type);

            return self::WIDTHS[$type][$size];
        }

        \PHPStan\dumpType($type);

        return null;
    }

    /**
     * @param array<string, array{x?: int}> $rows
     */
    public function literalInner(array $rows, string $key): int
    {
        if (! isset($rows[$key]['x'])) {
            \PHPStan\dumpType($rows);

            return 0;
        }

        \PHPStan\dumpType($rows[$key]);

        return $rows[$key]['x'];
    }
}
