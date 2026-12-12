<?php declare(strict_types=1);

namespace PhpDocInstanceof;

interface MustVerify {}

final class User {}

interface Request
{
    /** @return User|null */
    public function user();
}

final class Controller
{
    public function documented(Request $request): bool
    {
        return $request->user() instanceof MustVerify;
    }

    public function native(?User $user): bool
    {
        return $user instanceof MustVerify;
    }

    /** @param User $user */
    public function documentedTrue($user): bool
    {
        return $user instanceof User;
    }

    public function nativeTrue(User $user): bool
    {
        return $user instanceof User;
    }
}
