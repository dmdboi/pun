<?php

namespace Oracle\RecastClosureOffsets;

final class Lexer
{
    public static function unicode(string $text): string
    {
        return (string) preg_replace_callback(
            '/\\\\(?:u([0-9a-fA-F]{1,4})|U([0-9a-fA-F]{1,8}))/',
            fn (array $m): string => match (true) {
                $m[1] !== null || $m[2] !== null => mb_chr((int) hexdec((string) ($m[1] ?? $m[2])), 'UTF-8'),
                default => '',
            },
            $text,
            flags: PREG_UNMATCHED_AS_NULL,
        );
    }

    public static function untypedParameter(string $text): string
    {
        return (string) preg_replace_callback('/(a)|(b)/', fn ($m) => (string) ($m[1] ?? $m[2]), $text, flags: PREG_UNMATCHED_AS_NULL);
    }

    public static function nullable(?string $s): string
    {
        return (string) ($s ?? 'x');
    }
}
-----
<?php

namespace Oracle\RecastClosureOffsets;

final class Lexer
{
    public static function unicode(string $text): string
    {
        return (string) preg_replace_callback(
            '/\\\\(?:u([0-9a-fA-F]{1,4})|U([0-9a-fA-F]{1,8}))/',
            fn (array $m): string => match (true) {
                $m[1] !== null || $m[2] !== null => mb_chr((int) hexdec((string) ($m[1] ?? $m[2])), 'UTF-8'),
                default => '',
            },
            $text,
            flags: PREG_UNMATCHED_AS_NULL,
        );
    }

    public static function untypedParameter(string $text): string
    {
        return (string) preg_replace_callback('/(a)|(b)/', fn ($m) => (string) ($m[1] ?? $m[2]), $text, flags: PREG_UNMATCHED_AS_NULL);
    }

    public static function nullable(?string $s): string
    {
        return $s ?? 'x';
    }
}
