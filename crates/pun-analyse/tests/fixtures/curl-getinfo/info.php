<?php

declare(strict_types=1);

namespace Repro;

use CurlHandle;

final class Info
{
    /** @return array{int, string} */
    public function info(string $url): array
    {
        $ch = curl_init($url);

        return [
            curl_getinfo($ch, CURLINFO_RESPONSE_CODE),
            (string) curl_getinfo($ch, CURLINFO_REDIRECT_URL),
        ];
    }

    public function redirectUrl(CurlHandle $ch): string
    {
        return curl_getinfo($ch, CURLINFO_REDIRECT_URL);
    }

    public function totalTime(CurlHandle $ch): int
    {
        return curl_getinfo($ch, CURLINFO_TOTAL_TIME);
    }

    /** @return list<string> */
    public function cookies(CurlHandle $ch): array
    {
        return curl_getinfo($ch, CURLINFO_COOKIELIST);
    }

    public function unknownOption(CurlHandle $ch): string
    {
        return curl_getinfo($ch, 12345);
    }

    public function anyOption(CurlHandle $ch, int $option): string
    {
        return curl_getinfo($ch, $option);
    }

    public function allComponents(CurlHandle $ch): string
    {
        return curl_getinfo($ch);
    }

    public function nullOption(CurlHandle $ch): int
    {
        return curl_getinfo($ch, null);
    }
}
