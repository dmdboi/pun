<?php

declare(strict_types=1);

namespace Repro;

final class Escape
{
    public function octal(string $spec): string
    {
        $result = '';

        for ($i = 0; $i < 3; $i++) {
            $result .= chr(octdec($spec) & 0xFF);
        }

        return $result;
    }

    public function masked(int $byte): string
    {
        $result = '';

        foreach ([1, 2] as $_) {
            $result .= chr($byte & 0x7F);
        }

        return $result;
    }

    public function ored(int $byte): string
    {
        $result = '';

        foreach ([1, 2] as $_) {
            $result .= chr($byte | 0x80);
        }

        return $result;
    }

    public function shifted(int $byte): string
    {
        $result = '';

        foreach ([1, 2] as $_) {
            $result .= chr($byte >> 1);
        }

        return $result;
    }
}
