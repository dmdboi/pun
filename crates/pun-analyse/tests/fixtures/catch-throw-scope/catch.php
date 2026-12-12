<?php

declare(strict_types=1);

namespace CatchThrowScope;

use UnexpectedValueException;

final class Xargs
{
    /** @var list<string> */
    private array $pending = [];

    // The call throws before it changes `$this->pending`, so the catch sees the `array{}` it was assigned.
    /** @param list<string> $tokens */
    public function run(array $tokens, bool $exitIfExceeded): int
    {
        $this->pending = [];

        try {
            $this->collect($tokens);
        } catch (UnexpectedValueException) {
            if ($this->pending !== [] && ! $exitIfExceeded) {
                return 1;
            }
        }

        return 0;
    }

    // Negative control: `$this->pending` may already hold tokens where the call throws.
    /** @param list<string> $tokens */
    public function resume(array $tokens, bool $exitIfExceeded): int
    {
        $this->pending = $tokens;

        try {
            $this->collect($tokens);
        } catch (UnexpectedValueException) {
            if ($this->pending !== [] && ! $exitIfExceeded) {
                return 1;
            }
        }

        return 0;
    }

    /** @param list<string> $tokens */
    private function collect(array $tokens): void
    {
        foreach ($tokens as $token) {
            if ($token === '') {
                throw new UnexpectedValueException('read error');
            }

            $this->pending[] = $token;
        }
    }
}
