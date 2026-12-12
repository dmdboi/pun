<?php

namespace Oracle\AssertInstanceofProperty;

final class Word
{
    public function __construct(public string $text)
    {
    }
}

final class HereDoc
{
    public function __construct(public string $content)
    {
    }
}

final class Redirection
{
    public function __construct(public Word|HereDoc $target, public HereDoc $doc)
    {
    }
}

final class Printer
{
    public function __construct(private Word|HereDoc $own)
    {
    }

    /** @param list<Redirection> $redirections */
    public function loop(array $redirections): string
    {
        $out = '';
        foreach ($redirections as $redirection) {
            assert($redirection->target instanceof HereDoc);
            $out .= $redirection->target->content;
        }

        return $out;
    }

    public function twice(Redirection $r, Word|HereDoc $x): string
    {
        assert($r->target instanceof HereDoc);
        assert($r->target instanceof HereDoc);
        assert($x instanceof HereDoc);
        assert($x instanceof HereDoc);
        assert($r->doc instanceof HereDoc);

        return $r->target->content . $x->content;
    }

    public function self(): string
    {
        assert($this->own instanceof HereDoc);
        assert($this->own instanceof HereDoc);

        return $this->own->content;
    }
}
-----
<?php

namespace Oracle\AssertInstanceofProperty;

final class Word
{
    public function __construct(public string $text)
    {
    }
}

final class HereDoc
{
    public function __construct(public string $content)
    {
    }
}

final class Redirection
{
    public function __construct(public Word|HereDoc $target, public HereDoc $doc)
    {
    }
}

final class Printer
{
    public function __construct(private Word|HereDoc $own)
    {
    }

    /** @param list<Redirection> $redirections */
    public function loop(array $redirections): string
    {
        $out = '';
        foreach ($redirections as $redirection) {
            assert($redirection->target instanceof HereDoc);
            $out .= $redirection->target->content;
        }

        return $out;
    }

    public function twice(Redirection $r, Word|HereDoc $x): string
    {
        assert($r->target instanceof HereDoc);
        assert($r->target instanceof HereDoc);
        assert($x instanceof HereDoc);

        return $r->target->content . $x->content;
    }

    public function self(): string
    {
        assert($this->own instanceof HereDoc);

        return $this->own->content;
    }
}
