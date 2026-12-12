<?php

declare(strict_types=1);

namespace SpliceListProperty;

final readonly class Token
{
    public function __construct(public string $text, public int $end)
    {
    }
}

final class Lexer
{
    /** @var list<Token> */
    private array $tokens = [];

    /** @param list<string> $bodies */
    public function insertAfter(int $index, array $bodies): void
    {
        foreach ($bodies as $k => $body) {
            $delimiterToken = $this->tokens[$index + $k];
            array_splice($this->tokens, $index + $k + 1, 0, [new Token($body, $delimiterToken->end)]);
            \PHPStan\dumpType($this->tokens);
        }
    }

    /** @param list<Token> $tokens */
    public function local(array $tokens, int $i): void
    {
        array_splice($tokens, $i, 1);
        \PHPStan\dumpType($tokens);
        array_splice($tokens, $i, 0, 'x');
        \PHPStan\dumpType($tokens);
    }

    /** @param array<string, Token> $tokens */
    public function keyed(array $tokens, int $i): void
    {
        array_splice($tokens, $i, 1);
        \PHPStan\dumpType($tokens);
    }
}

/**
 * @template RK
 * @template RV
 * @param array<RK, RV> $r
 * @return ($r is array<RK, Token> ? list<RV> : list<string>)
 */
function shape(array $r): array
{
    return [];
}

\PHPStan\dumpType(shape([new Token('', 1)]));
\PHPStan\dumpType(shape(['x']));
