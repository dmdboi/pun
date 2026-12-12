<?php

declare(strict_types=1);

namespace Repro;

use Closure;

final class Printer
{
    /** @param list<string> $names */
    public function all(array $names): void
    {
        $items = [];

        foreach ($names as $name) {
            $items[] = fn (string $prefix) => $this->one($name, $prefix);
        }

        $this->chain($items);
    }

    public function nullBody(): void
    {
        $this->strings(fn (string $prefix) => null);
    }

    public function nullableBody(): void
    {
        $this->strings(fn (string $prefix) => $this->maybe($prefix));
    }

    public function declaredBody(): void
    {
        $this->strings(fn (string $prefix): ?int => $this->one($prefix, $prefix));
    }

    public function voidBody(): void
    {
        $this->strings(fn (string $prefix) => $this->one($prefix, $prefix));
    }

    private function one(string $name, string $prefix): void
    {
        echo $prefix.$name;
    }

    private function maybe(string $prefix): ?int
    {
        return $prefix === '' ? null : 1;
    }

    /** @param list<Closure(string): void> $items */
    private function chain(array $items): void
    {
        foreach ($items as $item) {
            $item('');
        }
    }

    /** @param Closure(string): string $item */
    private function strings(Closure $item): void
    {
        $item('');
    }
}
