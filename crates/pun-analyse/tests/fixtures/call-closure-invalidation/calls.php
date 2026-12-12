<?php

declare(strict_types=1);

namespace CallInvalidation;

use Closure;

use function PHPStan\dumpType;

final class Walker
{
    private bool $pruned = false;

    // A Closure that may be impure can change `$this`'s properties.
    /** @param Closure(string): void $expression */
    public function closure(string $path, Closure $expression): void
    {
        $this->pruned = false;
        $expression($path);
        dumpType($this->pruned);
    }

    // A plain callable and a pure Closure keep them.
    /**
     * @param callable(string): void $callback
     * @param pure-Closure(string): string $pure
     */
    public function callables(string $path, callable $callback, Closure $pure): void
    {
        $this->pruned = false;
        $callback($path);
        dumpType($this->pruned);
        $path = $pure($path);
        dumpType($this->pruned);
    }

    public function prune(): void
    {
        $this->pruned = true;
    }
}
