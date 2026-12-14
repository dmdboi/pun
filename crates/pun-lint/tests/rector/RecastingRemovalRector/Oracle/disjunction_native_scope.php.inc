<?php

declare(strict_types=1);

final class DisjunctionGuards
{
    private int $count = 0;

    /** @param list<string> $clauses */
    public function shifted(array $clauses, ?array $elseBody): void
    {
        array_shift($clauses);
        if ($clauses !== [] || $elseBody !== null) {
            if ($clauses !== []) {
                $this->shifted($clauses, $elseBody);
            } else {
                $this->statements((array) $elseBody);
            }
        }
    }

    public function counted(int $left, ?array $rest): void
    {
        if ($left !== 0 || $rest !== null) {
            if ($left === 0) {
                $this->statements((array) $rest);
            }
        }
    }

    public function direct(?array $rest): void
    {
        if ($rest !== null) {
            $this->statements((array) $rest);
        }
    }

    public function leaves(?array $left, ?array $rest): void
    {
        if ($left === null || $rest === null) {
            return;
        }
        $this->statements((array) $rest);
    }

    private function statements(array $statements): void
    {
        $this->count += count($statements);
    }
}
-----
<?php

declare(strict_types=1);

final class DisjunctionGuards
{
    private int $count = 0;

    /** @param list<string> $clauses */
    public function shifted(array $clauses, ?array $elseBody): void
    {
        array_shift($clauses);
        if ($clauses !== [] || $elseBody !== null) {
            if ($clauses !== []) {
                $this->shifted($clauses, $elseBody);
            } else {
                $this->statements((array) $elseBody);
            }
        }
    }

    public function counted(int $left, ?array $rest): void
    {
        if ($left !== 0 || $rest !== null) {
            if ($left === 0) {
                $this->statements((array) $rest);
            }
        }
    }

    public function direct(?array $rest): void
    {
        if ($rest !== null) {
            $this->statements($rest);
        }
    }

    public function leaves(?array $left, ?array $rest): void
    {
        if ($left === null || $rest === null) {
            return;
        }
        $this->statements($rest);
    }

    private function statements(array $statements): void
    {
        $this->count += count($statements);
    }
}
