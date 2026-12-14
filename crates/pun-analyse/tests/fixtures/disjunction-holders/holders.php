<?php

declare(strict_types=1);

use function PHPStan\dumpType;

final class DisjunctionHolders
{
    /**
     * @param list<string> $clauses
     * @param array<string>|null $elseBody
     */
    public function shifted(array $clauses, ?array $elseBody): void
    {
        array_shift($clauses);
        if ($clauses !== [] || $elseBody !== null) {
            if ($clauses !== []) {
                dumpType($elseBody);
            } else {
                dumpType($elseBody);
            }
        }
    }

    /** @param array<string>|null $rest */
    public function counted(int $left, ?array $rest): void
    {
        if ($left !== 0 || $rest !== null) {
            if ($left === 0) {
                dumpType($rest);
            }
        }
    }
}
