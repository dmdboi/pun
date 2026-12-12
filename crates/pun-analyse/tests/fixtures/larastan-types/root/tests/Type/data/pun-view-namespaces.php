<?php

namespace PunViewNamespaces;

final class Views
{
    public function page(): string
    {
        return view('punpages::auth.login')->render();
    }

    public function missing(): string
    {
        return view('punpages::does-not-exist')->render();
    }

    public function missingDirectory(): string
    {
        return view('punnowhere::auth.login')->render();
    }

    public function published(): string
    {
        return view('punpublished::auth.login')->render();
    }

    public function replaced(): string
    {
        return view('punpackage::auth.login')->render();
    }
}
