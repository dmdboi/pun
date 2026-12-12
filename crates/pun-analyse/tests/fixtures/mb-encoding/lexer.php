<?php

declare(strict_types=1);

namespace Repro;

final class Lexer
{
    public static function unicode(string $text): string
    {
        return (string) preg_replace_callback(
            '/\\\\u([0-9a-fA-F]{1,4})/',
            fn (array $m): string => mb_chr((int) hexdec($m[1]), 'UTF-8'),
            $text,
        );
    }

    public function alias(int $code): string
    {
        return mb_chr($code, 'utf8');
    }

    public function defaultEncoding(int $code): string
    {
        return mb_chr($code);
    }

    public function nullEncoding(int $code): string
    {
        return mb_chr($code, null);
    }

    public function unknownEncoding(int $code, string $encoding): string
    {
        return mb_chr($code, $encoding);
    }

    public function ord(string $char): string
    {
        return mb_ord($char, 'UTF-8');
    }

    public function setEncoding(): string
    {
        return mb_internal_encoding('UTF-8');
    }

    public function getEncoding(): int
    {
        return mb_internal_encoding();
    }
}
