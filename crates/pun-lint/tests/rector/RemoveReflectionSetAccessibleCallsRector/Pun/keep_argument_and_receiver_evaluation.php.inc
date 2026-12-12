<?php

function toggle(ReflectionClass $class, string $name): void
{
    $property = $class->getProperty($name);
    $property->setAccessible(checkPermission());
    (new ReflectionProperty($name, 'value'))->setAccessible(checkPermission());
    $property->setAccessible(...[true]);
    $property->setAccessible(...true);
    $property->setAccessible();
    $class->getProperty($name)->setAccessible(true);
}
