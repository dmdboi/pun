<?php

declare(strict_types=1);

namespace App;

use function PHPStan\dumpType;

final class Images
{
    /** @param list<\GdImage|false> $parts */
    public function width(array $parts): int
    {
        if (in_array(false, $parts, true)) {
            return 0;
        }

        return array_sum(array_map(imagesx(...), $parts));
    }

    /** @param list<int|false> $at */
    public function allPositive(array $at): bool
    {
        return ! in_array(false, $at, true) && array_all($at, static fn (int $index): bool => $index > 0);
    }
}

/**
 * @param array<string, string|null> $map
 * @param list<'a'|'b'> $letters
 * @param list<int|false> $loose
 * @param list<int|false> $kept
 * @param array<string, int> $ids
 */
function narrowing(array $map, array $letters, array $loose, array $kept, array $ids, int $id): void
{
    if (! in_array(null, $map, true)) {
        dumpType($map);
    }
    if (! in_array('a', $letters, true)) {
        dumpType($letters);
    }
    if (! in_array(false, $loose)) {
        dumpType($loose);
    }
    if (in_array(false, $kept, true)) {
        dumpType($kept);
    }
    if (in_array($id, $ids, true)) {
        dumpType($ids);
    }
}

final class Paste
{
    // A loop condition's in_array() narrows each pass's haystack, not the first pass's `list<true>`.
    /** @param list<string> $files */
    public function parallel(array $files): int
    {
        $count = count($files);
        $open = array_fill(0, $count, true);
        $lines = 0;

        for ($i = 0; $i < $count && in_array(true, $open, true); $i++) {
            if ($open[$i] && $files[$i] !== '') {
                $lines++;

                continue;
            }

            $open[$i] = false;
        }

        return $lines;
    }

    /** @param list<string> $files */
    public function drain(array $files): void
    {
        $open = array_fill(0, count($files), true);
        while (in_array(true, $open, true)) {
            dumpType($open);
            $open[0] = false;
        }
    }
}

final class Flags
{
    // A false in_array() leaves the haystack as it was: it is never narrowed to empty.
    /** @param array<int, string> $args */
    public function dirs(array $args): string
    {
        if (in_array('-c', $args, true)) {
            return 'cleared';
        }

        dumpType($args);
        $perLine = in_array('-p', $args, true) || in_array('-v', $args, true);

        return $perLine ? 'lines' : 'one';
    }

    /** @param list<string> $args */
    public function negated(array $args): void
    {
        if (! in_array('-c', $args, true)) {
            dumpType($args);
        } else {
            dumpType($args);
        }
    }

    /** @param non-empty-list<string> $args */
    public function alreadyNonEmpty(array $args): void
    {
        if (in_array('-c', $args, true)) {
            return;
        }

        dumpType($args);
    }
}
