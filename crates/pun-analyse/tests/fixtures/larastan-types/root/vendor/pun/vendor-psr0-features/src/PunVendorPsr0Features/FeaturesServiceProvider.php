<?php

namespace PunVendorPsr0Features;

use Illuminate\Support\ServiceProvider;

class FeaturesServiceProvider extends ServiceProvider
{
    /** @var array<int, class-string<Features\Feature>> */
    protected static $features = [
        Features\SchedulingFeature::class,
    ];

    public function register(): void
    {
        $this->registerFeatures();
    }

    protected function registerFeatures(): void
    {
        foreach (self::$features as $feature) {
            $this->app->singleton($feature);
        }

        foreach (self::$features as $feature) {
            $this->app->make($feature)->register();
        }
    }
}
