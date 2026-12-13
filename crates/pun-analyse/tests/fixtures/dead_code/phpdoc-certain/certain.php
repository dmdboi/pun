<?php declare(strict_types=1);

namespace PhpDocCertain;

final class Item
{
    public function name(): string
    {
        return 'item';
    }
}

final class Holder
{
    /** @return Item */
    public function item()
    {
        return new Item();
    }

    /** @return list<string> */
    public function names()
    {
        return ['a'];
    }

    /** @return array<int, string> */
    public function labels()
    {
        return [1 => 'a'];
    }

    /** @return list<Item> */
    public function items()
    {
        return [new Item()];
    }
}

final class Checks
{
    public function documentedIdentical(Holder $holder): bool
    {
        return $holder->item() === null;
    }

    public function nativeIdentical(Item $item): bool
    {
        return $item === null;
    }

    public function documentedNotIdentical(Holder $holder): bool
    {
        return $holder->item() !== null;
    }

    public function nativeNotIdentical(Item $item): bool
    {
        return $item !== null;
    }

    public function documentedNullsafe(Holder $holder): string
    {
        return $holder->item()?->name();
    }

    public function nativeNullsafe(Item $item): string
    {
        return $item?->name();
    }

    /** @return list<string> */
    public function documentedValues(Holder $holder): array
    {
        return array_values($holder->names());
    }

    /** @return list<string> */
    public function nativeValues(): array
    {
        $names = ['a', 'b'];

        return array_values($names);
    }

    /** @return list<Item> */
    public function documentedFilter(Holder $holder): array
    {
        return array_filter($holder->items());
    }

    public function documentedTypeCheck(Holder $holder): bool
    {
        return is_array($holder->labels());
    }

    /** @param array<int, string> $labels */
    public function nativeTypeCheck(array $labels): bool
    {
        return is_array($labels);
    }

    public function documentedUnreachable(Holder $holder): int
    {
        if (is_array($holder->labels())) {
            return 1;
        }

        return 2;
    }
}
