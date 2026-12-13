<?php

namespace PunVendorPsr0Features\Features;

use Illuminate\Console\Scheduling\Event as SchedulingEvent;

class SchedulingFeature extends Feature
{
    public function register(): void
    {
        SchedulingEvent::macro('punMonitor', function (?string $slug = null): static {
            return $this;
        });
    }
}
