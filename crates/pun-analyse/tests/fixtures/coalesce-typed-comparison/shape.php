<?php

declare(strict_types=1);

namespace CoalesceTypedComparison;

use function PHPStan\dumpType;

final class Tracker
{
    /** @var array{label: string, size: int|null, notes?: list<string>, seen?: bool}|null */
    public ?array $current = null;

    public function switchTo(string $label, ?int $size = null): void
    {
        $keep = ($this->current['label'] ?? null) === $label
            ? array_intersect_key($this->current, array_flip(['notes', 'seen']))
            : [];

        $this->current = ['label' => $label, 'size' => $size, ...$keep];
    }

    public function dropSize(string $label): void
    {
        $keep = ($this->current['label'] ?? null) === $label
            ? array_intersect_key($this->current, array_flip(['notes', 'seen']))
            : [];

        dumpType(['label' => $label, ...$keep]);
    }

    /** @param array{label: string, size: int|null}|null $row */
    public function narrow(?array $row, string $label, ?int $size): void
    {
        if (($row['label'] ?? null) === $label) {
            dumpType($row);
        } else {
            dumpType($row);
        }
        if ($label === ($row['label'] ?? null)) {
            dumpType($row);
        }
        if (($row['size'] ?? null) === $size) {
            dumpType($row);
        }
    }
}
