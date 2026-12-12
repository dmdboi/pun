<?php

namespace Rector\Tests\DeadCode\Rector\FunctionLike\NarrowWideUnionReturnTypeRector\OraclePhp81;

final class VoidCallArrow
{
    public function validate(string $url): void
    {
        if ($url === '') {
            throw new \RuntimeException('denied');
        }
    }

    public function find(string $url): ?object
    {
        return $url === '' ? null : new \stdClass();
    }

    public function check(string $url): ?object
    {
        $validate = fn (): ?object => $this->validate($url);
        $find = fn (): ?object => $this->find($url);

        return $validate() ?? $find();
    }

    private function either(bool $flag): ?\stdClass
    {
        if ($flag) {
            return null;
        }

        return new \stdClass();
    }
}
-----
<?php

namespace Rector\Tests\DeadCode\Rector\FunctionLike\NarrowWideUnionReturnTypeRector\OraclePhp81;

final class VoidCallArrow
{
    public function validate(string $url): void
    {
        if ($url === '') {
            throw new \RuntimeException('denied');
        }
    }

    public function find(string $url): ?object
    {
        return $url === '' ? null : new \stdClass();
    }

    public function check(string $url): ?object
    {
        $validate = fn (): never => $this->validate($url);
        $find = fn (): ?object => $this->find($url);

        return $validate() ?? $find();
    }

    private function either(bool $flag): ?\stdClass
    {
        if ($flag) {
            return null;
        }

        return new \stdClass();
    }
}
