<?php

trait Accessor
{
    public function toggle(): void
    {
        $property = $this->property();
        $property->setAccessible(true);
    }
}
