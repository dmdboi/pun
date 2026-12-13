<?php

declare(strict_types=1);

namespace EnumExistsNarrowing;

interface Translatable
{
}

function enumOnly(string $class): void
{
    if (enum_exists($class)) {
        \PHPStan\dumpType($class);
    } else {
        \PHPStan\dumpType($class);
    }
}

function enumThenIsA(string $class): void
{
    if (enum_exists($class) && is_a($class, Translatable::class, true)) {
        \PHPStan\dumpType($class);
    }
}

function isAThenEnum(string $class): void
{
    if (is_a($class, Translatable::class, true) && enum_exists($class)) {
        \PHPStan\dumpType($class);
    }
}

function classThenIsA(string $class): void
{
    if (class_exists($class) && is_a($class, Translatable::class, true)) {
        \PHPStan\dumpType($class);
    }
}

function interfaceOnly(string $class): void
{
    if (interface_exists($class)) {
        \PHPStan\dumpType($class);
    }
}

/** @return list<class-string<Translatable&\UnitEnum>> */
function translatableEnums(string $class): array
{
    $enums = [];

    if (enum_exists($class) && is_a($class, Translatable::class, true)) {
        $enums[] = $class;
    }

    return $enums;
}
