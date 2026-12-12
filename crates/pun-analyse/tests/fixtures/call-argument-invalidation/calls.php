<?php

declare(strict_types=1);

namespace CallInvalidation;

use function PHPStan\dumpType;

final class Context
{
    public int $n = 0;
}

final class Walker
{
    private ?string $data = null;

    public function __construct(private readonly Context $context)
    {
    }

    private function resolvePath(Context $context, string $path): string
    {
        return '/'.$path;
    }

    private function touch(Context $context): void
    {
        $context->n++;
    }

    public static function resolveStatic(Context $context, string $path): string
    {
        return $path;
    }

    // An object passed to a call that may have no side effects leaves the other properties.
    public function arguments(Context $local): void
    {
        if ($this->data !== null) {
            $path = $this->resolvePath($this->context, 'backup');
            dumpType($this->data);
            $path = $this->resolvePath($local, $path);
            dumpType($this->data);
            $path = self::resolveStatic($local, $path);
            dumpType($this->data);
        }
    }

    // A call with side effects on `$this` forgets them.
    public function sideEffects(Context $local): void
    {
        if ($this->data !== null) {
            $this->touch($local);
            dumpType($this->data);
        }
    }

    public function load(string $data): void
    {
        $this->data = $data;
    }
}
