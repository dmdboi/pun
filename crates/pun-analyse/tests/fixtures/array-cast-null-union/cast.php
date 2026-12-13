<?php

declare(strict_types=1);

namespace ArrayCastNullUnion;

/** @param string|array<mixed>|null $value */
function stringFirst($value): void
{
    \PHPStan\dumpType((array) $value);
}

/** @param null|string|array<mixed> $value */
function nullFirst($value): void
{
    \PHPStan\dumpType((array) $value);
}

/** @param string|null|array<mixed> $value */
function nullMiddle($value): void
{
    \PHPStan\dumpType((array) $value);
}

/** @param array<mixed>|string|null $value */
function arrayFirst($value): void
{
    \PHPStan\dumpType((array) $value);
}

/** @param int|array<string, int>|null $value */
function intFirst($value): void
{
    \PHPStan\dumpType((array) $value);
}

/** @param string|array<mixed> $value */
function withoutNull($value): void
{
    \PHPStan\dumpType((array) $value);
}

/** @param list<int>|string|null $value */
function listMember($value): void
{
    \PHPStan\dumpType((array) $value);
}

/**
 * @param string|array<mixed>|null $previousInput
 * @return array<mixed>
 */
function fields($previousInput): array
{
    $fields = [];
    foreach ((array) $previousInput as $key => $field) {
        \PHPStan\dumpType($key);
        \PHPStan\dumpType($field);
        $fields[$key] = $field;
    }

    return $fields;
}
