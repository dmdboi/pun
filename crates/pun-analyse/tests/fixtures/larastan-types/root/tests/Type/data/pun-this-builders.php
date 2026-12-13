<?php

declare(strict_types=1);

namespace PunThisBuilders;

use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\HasMany;

use function PHPStan\Testing\assertType;

final class Comment extends Model
{
}

class Post extends Model
{
    /** @return HasMany<Comment, $this> */
    public function comments(): HasMany
    {
        return $this->hasMany(Comment::class);
    }

    /** @param Builder<$this> $query */
    public function scopeTyped(Builder $query): void
    {
        $query->whereHas('comments', function (Builder $query): void {
            assertType('Illuminate\Database\Eloquent\Builder<PunThisBuilders\Comment>', $query);
        });
    }

    /** @param Builder<$this> $query */
    public function scopeUntyped(Builder $query): void
    {
        $query->whereHas('comments', function ($query): void {
            assertType('Illuminate\Database\Eloquent\Builder<PunThisBuilders\Comment>', $query);
        });
    }

    /** @param Builder<$this> $query */
    public function scopeWrongCount(Builder $query): void
    {
        $query->whereHas('comments', function (Builder $query): void {
            $query->where('approved', true);
        }, '>=', 'one');
    }
}
