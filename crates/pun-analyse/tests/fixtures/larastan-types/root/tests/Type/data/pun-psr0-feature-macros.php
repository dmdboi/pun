<?php

declare(strict_types=1);

namespace PunPsr0FeatureMacros;

use Illuminate\Console\Scheduling\Schedule;

use function PHPStan\Testing\assertType;

function schedule(Schedule $schedule): void
{
    assertType('Illuminate\Console\Scheduling\Event', $schedule->command('inspire')->daily()->punMonitor());
    assertType('Illuminate\Console\Scheduling\CallbackEvent', $schedule->call(fn () => null)->hourly()->punMonitor('hourly'));
    $schedule->command('inspire')->daily()->punMissing();
}
