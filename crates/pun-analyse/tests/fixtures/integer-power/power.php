<?php

declare(strict_types=1);

namespace Repro;

final class Power
{
    public function round(int $micros, int $precision): int
    {
        if ($precision > 0) {
            $unit = 10 ** (6 - $precision);

            return intdiv($micros, $unit);
        }

        return $micros;
    }

    public function digit(int $micros, int $place): int
    {
        return intdiv($micros, 10 ** $place);
    }

    /** @param int<min, 6> $e */
    public function upperBound(int $e): string
    {
        return 10 ** $e;
    }

    /** @param int<-3, 4> $r */
    public function negativeExponent(int $r): string
    {
        return 10 ** $r;
    }

    /** @param int<-2, 3> $b */
    public function rangeBase(int $b): string
    {
        return $b ** 3;
    }

    /** @param int<2, 5> $b */
    public function reversedBounds(int $b): string
    {
        return (-2) ** $b;
    }

    public function exponentOne(int $i): string
    {
        return $i ** 1;
    }

    public function exponentZero(int $i): string
    {
        return $i ** 0;
    }

    public function floatBase(float $f, int $i): int
    {
        return intdiv(1, $f ** $i);
    }

    public function powFunction(int $i): string
    {
        return pow(10, $i);
    }
}
