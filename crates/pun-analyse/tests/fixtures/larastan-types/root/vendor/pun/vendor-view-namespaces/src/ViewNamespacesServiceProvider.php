<?php

namespace PunVendorViewNamespaces;

use Illuminate\Support\ServiceProvider;

class ViewNamespacesServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        $this->mergeConfigFrom(__DIR__.'/../config/punviews.php', 'punviews');
        $this->mergeConfigFrom(__DIR__.'/../config/punpublished.php', 'punpublished');
    }

    public function boot(): void
    {
        foreach (config('punviews.component_namespaces', []) as $namespace => $location) {
            if (! is_dir($location)) continue;

            app('view')->addNamespace($namespace, $location);
        }

        foreach (config('punpublished.component_namespaces', []) as $namespace => $location) {
            if (! is_dir($location)) continue;

            app('view')->addNamespace($namespace, $location);
        }
    }
}
