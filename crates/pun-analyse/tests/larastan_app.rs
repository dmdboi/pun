use std::path::Path;

use pun_analyse::{Project, run};
use pun_phpstan::{Array, Key, Value as Parameter};
use serde_json::Value;

#[test]
fn larastan_app_extensions() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/larastan-app");
    let oracle: Value =
        serde_json::from_str(include_str!("fixtures/larastan-app/expected-phpstan.json")).unwrap();
    let mut parameters = Array::new();
    parameters.set(Key::from("level"), Parameter::Str("max".into()));
    parameters.set(Key::from("noModelMake"), Parameter::Bool(true));
    let mut project = Project::from_config(&root, &parameters);
    project.analysed = vec![
        root.join("app/Probe.php"),
        root.join("app/Console/Commands/ProbeCommand.php"),
    ];
    project.scanned = vec![
        root.join("laravel.php"),
        root.join("app/Models/User.php"),
        root.join("vendor/laravel/framework/src/Illuminate/Foundation/Application.php"),
    ];
    let prefix = format!("{}/", root.display());
    let mut got: Vec<_> = run(&project)
        .unwrap()
        .into_iter()
        .map(|e| {
            (
                e.file.strip_prefix(&prefix).unwrap_or(&e.file).to_string(),
                e.line,
                e.identifier,
                e.message,
            )
        })
        .collect();
    let mut want: Vec<_> = oracle
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["file"].as_str().unwrap_or("app/Probe.php").to_string(),
                e["line"].as_i64().unwrap(),
                e["identifier"].as_str().unwrap().to_string(),
                e["message"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    got.sort();
    want.sort();
    assert_eq!(got, want);
}

#[test]
fn bundled_stubs_without_larastan() {
    let root = std::env::temp_dir().join(format!("pun-bundled-stubs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let framework = root.join("vendor/laravel/framework/src/Illuminate/Foundation");
    std::fs::create_dir_all(&framework).unwrap();
    std::fs::create_dir_all(root.join("routes")).unwrap();
    std::fs::write(
        framework.join("Application.php"),
        "<?php\n\nnamespace Illuminate\\Foundation;\n\nclass Application\n{\n    const VERSION = '13.3.0';\n}\n",
    )
    .unwrap();
    std::fs::write(
        root.join("laravel.php"),
        "<?php\n\nnamespace Illuminate\\Contracts\\Console {\n    interface Kernel {}\n}\n\nnamespace Illuminate\\Console {\n    class Command\n    {\n        public function comment(string $string): void {}\n    }\n}\n\nnamespace Illuminate\\Foundation\\Console {\n    class ClosureCommand extends \\Illuminate\\Console\\Command {}\n\n    class Kernel implements \\Illuminate\\Contracts\\Console\\Kernel\n    {\n        public function command($signature, \\Closure $callback)\n        {\n            return new ClosureCommand;\n        }\n    }\n}\n",
    )
    .unwrap();
    std::fs::write(
        root.join("routes/console.php"),
        "<?php\n\n(new \\Illuminate\\Foundation\\Console\\Kernel)->command('inspire', function () {\n    $this->comment('hi');\n    $this->missing();\n});\n",
    )
    .unwrap();
    let mut parameters = Array::new();
    parameters.set(Key::from("level"), Parameter::Str("5".into()));
    parameters.set(Key::from("noModelMake"), Parameter::Bool(true));
    let mut project = Project::from_config(&root, &parameters);
    project.analysed = vec![root.join("routes/console.php")];
    project.scanned = vec![root.join("laravel.php"), framework.join("Application.php")];
    let got: Vec<_> = (run(&project).unwrap().into_iter())
        .map(|e| (e.line, e.identifier, e.message))
        .collect();
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(
        got,
        [(
            5,
            "method.notFound".to_string(),
            "Call to an undefined method Illuminate\\Foundation\\Console\\ClosureCommand::missing().".to_string()
        )]
    );
}

/// `'queue.connection' => [Queue::class]` makes the contract its own alias. A method the contract lacks used to
/// forward from the contract to itself until the stack overflowed; Larastan's container resolves a concrete queue
/// without the method, so PHPStan reports it as undefined.
#[test]
fn self_aliased_contract() {
    let root = std::env::temp_dir().join(format!("pun-self-alias-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let framework = root.join("vendor/laravel/framework/src/Illuminate/Foundation");
    std::fs::create_dir_all(&framework).unwrap();
    std::fs::create_dir_all(root.join("app")).unwrap();
    std::fs::write(
        framework.join("Application.php"),
        "<?php\n\nnamespace Illuminate\\Foundation;\n\nclass Application\n{\n    const VERSION = '13.3.0';\n\n    public function registerCoreContainerAliases()\n    {\n        foreach ([\n            'queue.connection' => [\\Illuminate\\Contracts\\Queue\\Queue::class],\n        ] as $key => $aliases) {\n            foreach ($aliases as $alias) {\n                $this->alias($key, $alias);\n            }\n        }\n    }\n}\n",
    )
    .unwrap();
    std::fs::write(
        root.join("laravel.php"),
        "<?php\n\nnamespace Illuminate\\Contracts\\Queue;\n\ninterface Queue\n{\n    public function size($queue = null);\n}\n",
    )
    .unwrap();
    std::fs::write(
        root.join("app/Probe.php"),
        "<?php\n\nfunction probe(\\Illuminate\\Contracts\\Queue\\Queue $queue): void\n{\n    $queue->size();\n    $queue->assertPushed('job');\n}\n",
    )
    .unwrap();
    let mut parameters = Array::new();
    parameters.set(Key::from("level"), Parameter::Str("max".into()));
    parameters.set(Key::from("noModelMake"), Parameter::Bool(true));
    let mut project = Project::from_config(&root, &parameters);
    project.analysed = vec![root.join("app/Probe.php")];
    project.scanned = vec![root.join("laravel.php"), framework.join("Application.php")];
    let got: Vec<_> = (run(&project).unwrap().into_iter())
        .map(|e| (e.line, e.identifier, e.message))
        .collect();
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(
        got,
        [(
            6,
            "method.notFound".to_string(),
            "Call to an undefined method Illuminate\\Contracts\\Queue\\Queue::assertPushed()."
                .to_string()
        )]
    );
}

/// The auth model's `@mixin` names an auth contract it implements (spatie's HasOneTimePasswords carries
/// `@mixin Model&Authenticatable`), and AuthsMethodsExtension finds the contract's methods on the auth model again. A
/// method nobody declares used to go round that loop until the stack overflowed: MixinMethodsClassReflectionExtension
/// skips a mixin it is already looking the method up on, so PHPStan reports it as undefined. The intersection mixin
/// is no wildcard for properties either. A plain class with the same mixin still finds the contract's method and the
/// model's property through it. src/ is the same as in a Laravel 12.77.0 app with PHPStan 2.3.5, Larastan 3.15.0 and
/// `App\Models\User` as the auth model, whose errors at level 7 these are.
#[test]
fn auth_model_mixing_in_its_contract() {
    let root = std::env::temp_dir().join(format!("pun-auth-mixin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let framework = root.join("vendor/laravel/framework/src/Illuminate/Foundation");
    for dir in [
        framework.clone(),
        root.join("config"),
        root.join("src/Models"),
    ] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let write = |path: &str, contents: &str| std::fs::write(root.join(path), contents).unwrap();
    std::fs::write(
        framework.join("Application.php"),
        "<?php\n\nnamespace Illuminate\\Foundation;\n\nclass Application\n{\n    const VERSION = '12.77.0';\n}\n",
    )
    .unwrap();
    write(
        "config/auth.php",
        r"<?php

return [
    'defaults' => ['guard' => 'web'],
    'guards' => ['web' => ['driver' => 'session', 'provider' => 'users']],
    'providers' => ['users' => ['driver' => 'eloquent', 'model' => App\Models\User::class]],
];
",
    );
    write(
        "laravel.php",
        r"<?php

namespace Illuminate\Contracts\Auth {
    interface Authenticatable
    {
        /** @return string */
        public function getAuthIdentifierName();
    }

    interface CanResetPassword
    {
        /** @return string */
        public function getEmailForPasswordReset();
    }
}

namespace Illuminate\Contracts\Auth\Access {
    interface Authorizable
    {
        /** @return bool */
        public function can($abilities, $arguments = []);
    }
}

namespace Illuminate\Database\Eloquent {
    /** @template TModel of Model */
    class Builder
    {
    }

    abstract class Model
    {
        /** @var bool */
        public $exists = false;

        public function __get($key)
        {
        }

        public function __call($method, $parameters)
        {
        }

        public static function __callStatic($method, $parameters)
        {
        }
    }
}

namespace Illuminate\Foundation\Auth {
    class User extends \Illuminate\Database\Eloquent\Model implements
        \Illuminate\Contracts\Auth\Authenticatable,
        \Illuminate\Contracts\Auth\Access\Authorizable,
        \Illuminate\Contracts\Auth\CanResetPassword
    {
        public function getAuthIdentifierName()
        {
            return 'id';
        }

        public function getEmailForPasswordReset()
        {
            return '';
        }

        public function can($abilities, $arguments = [])
        {
            return true;
        }
    }
}
",
    );
    write(
        "src/Models/User.php",
        r"<?php

namespace App\Models;

use Illuminate\Contracts\Auth\Authenticatable;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Foundation\Auth\User as Base;

/** @mixin Model&Authenticatable */
class User extends Base
{
}
",
    );
    write(
        "src/Models/Single.php",
        r"<?php

namespace App\Models;

use Illuminate\Contracts\Auth\Authenticatable;
use Illuminate\Foundation\Auth\User as Base;

/** @mixin Authenticatable */
class Single extends Base
{
}
",
    );
    write(
        "src/Models/Plain.php",
        r"<?php

namespace App\Models;

use Illuminate\Foundation\Auth\User as Base;

class Plain extends Base
{
}
",
    );
    write(
        "src/Models/Wrapper.php",
        r"<?php

namespace App\Models;

use Illuminate\Contracts\Auth\Authenticatable;
use Illuminate\Database\Eloquent\Model;

/** @mixin Model&Authenticatable */
class Wrapper
{
    /** @param array<mixed> $arguments */
    public function __call(string $method, array $arguments): mixed
    {
        return null;
    }

    public function __get(string $name): mixed
    {
        return null;
    }
}
",
    );
    write(
        "src/Caller.php",
        r"<?php

namespace App;

use App\Models\Plain;
use App\Models\Single;
use App\Models\User;
use App\Models\Wrapper;

class Caller
{
    public function user(User $user): string
    {
        $user->missingMethod();
        $user->getAuthIdentifierName();

        return $user->missingProperty;
    }

    public function single(Single $user): string
    {
        $user->missingMethod();
        $user->getAuthIdentifierName();

        return $user->missingProperty;
    }

    public function plain(Plain $user): string
    {
        $user->missingMethod();

        return $user->missingProperty;
    }

    public function wrapper(Wrapper $wrapper): bool
    {
        $wrapper->getAuthIdentifierName();
        $wrapper->missingMethod();
        $value = $wrapper->missingProperty;

        return $wrapper->exists;
    }
}
",
    );
    let mut parameters = Array::new();
    parameters.set(Key::from("level"), Parameter::Int(7));
    parameters.set(Key::from("noModelMake"), Parameter::Bool(true));
    let mut project = Project::from_config(&root, &parameters);
    project.analysed = [
        "Caller",
        "Models/User",
        "Models/Single",
        "Models/Plain",
        "Models/Wrapper",
    ]
    .iter()
    .map(|f| root.join(format!("src/{f}.php")))
    .collect();
    project.scanned = vec![root.join("laravel.php"), framework.join("Application.php")];
    let mut got: Vec<_> = (run(&project).unwrap().into_iter())
        .map(|e| (e.line, e.identifier, e.message))
        .collect();
    std::fs::remove_dir_all(&root).unwrap();
    got.sort();
    let error =
        |line, identifier: &str, message: &str| (line, identifier.to_string(), message.to_string());
    let method = "method.notFound";
    let property = "property.notFound";
    assert_eq!(
        got,
        [
            error(
                14,
                method,
                "Call to an undefined method App\\Models\\User::missingMethod()."
            ),
            error(
                17,
                property,
                "Access to an undefined property App\\Models\\User::$missingProperty."
            ),
            error(
                22,
                method,
                "Call to an undefined method App\\Models\\Single::missingMethod()."
            ),
            error(
                25,
                property,
                "Access to an undefined property App\\Models\\Single::$missingProperty."
            ),
            error(
                30,
                method,
                "Call to an undefined method App\\Models\\Plain::missingMethod()."
            ),
            error(
                32,
                property,
                "Access to an undefined property App\\Models\\Plain::$missingProperty."
            ),
            error(
                38,
                method,
                "Call to an undefined method App\\Models\\Wrapper::missingMethod()."
            ),
            error(
                39,
                property,
                "Access to an undefined property App\\Models\\Wrapper::$missingProperty."
            ),
        ]
    );
}

/// Larastan asks the booted container for `app(ExceptionHandler::class)`: bootstrap/app.php's `withExceptions()` binds
/// the framework's handler, and a discovered package's provider (Collision's) binds its own over it. PHPStan 2.3.7
/// with Larastan 3.15.0 in a Laravel 13.44.1 app dumps `Illuminate\Foundation\Exceptions\Handler` without Collision
/// and `NunoMaduro\Collision\Adapters\Laravel\ExceptionHandler` with it.
#[test]
fn bootstrap_container_bindings() {
    let analyse = |package: bool| {
        let root = std::env::temp_dir().join(format!(
            "pun-bootstrap-bindings-{package}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let framework = root.join("vendor/laravel/framework/src/Illuminate/Foundation");
        std::fs::create_dir_all(&framework).unwrap();
        std::fs::create_dir_all(root.join("bootstrap")).unwrap();
        std::fs::create_dir_all(root.join("app")).unwrap();
        std::fs::write(
            framework.join("Application.php"),
            "<?php\n\nnamespace Illuminate\\Foundation;\n\nclass Application\n{\n    const VERSION = '13.44.1';\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("bootstrap/app.php"),
            "<?php\n\nreturn Application::configure(basePath: dirname(__DIR__))\n    ->withExceptions(function ($exceptions): void {\n    })->create();\n",
        )
        .unwrap();
        std::fs::write(
            root.join("laravel.php"),
            "<?php\n\nnamespace Illuminate\\Contracts\\Debug {\n    interface ExceptionHandler {}\n}\n\nnamespace Illuminate\\Foundation\\Exceptions {\n    class Handler implements \\Illuminate\\Contracts\\Debug\\ExceptionHandler\n    {\n        public function renderable(callable $renderUsing): static\n        {\n            return $this;\n        }\n    }\n}\n\nnamespace {\n    function app($abstract = null, array $parameters = []) {}\n}\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join("vendor/composer")).unwrap();
        if package {
            let src = root.join("vendor/nunomaduro/collision/src/Adapters/Laravel");
            std::fs::create_dir_all(&src).unwrap();
            std::fs::write(
                root.join("vendor/composer/installed.json"),
                r#"{"packages": [{"name": "nunomaduro/collision", "install-path": "../nunomaduro/collision", "autoload": {"psr-4": {"NunoMaduro\\Collision\\": "src/"}}, "extra": {"laravel": {"providers": ["NunoMaduro\\Collision\\Adapters\\Laravel\\CollisionServiceProvider"]}}}]}"#,
            )
            .unwrap();
            std::fs::write(
                src.join("CollisionServiceProvider.php"),
                "<?php\n\nnamespace NunoMaduro\\Collision\\Adapters\\Laravel;\n\nuse Illuminate\\Contracts\\Debug\\ExceptionHandler as ExceptionHandlerContract;\n\nclass CollisionServiceProvider\n{\n    public function register(): void\n    {\n        $this->app->singleton(\n            ExceptionHandlerContract::class,\n            function ($app) {\n                return new ExceptionHandler($app);\n            }\n        );\n    }\n}\n",
            )
            .unwrap();
            std::fs::write(
                src.join("ExceptionHandler.php"),
                "<?php\n\nnamespace NunoMaduro\\Collision\\Adapters\\Laravel;\n\nfinal class ExceptionHandler implements \\Illuminate\\Contracts\\Debug\\ExceptionHandler\n{\n    public function renderable(callable $renderUsing): void {}\n}\n",
            )
            .unwrap();
        }
        std::fs::write(
            root.join("app/Probe.php"),
            "<?php\n\nuse Illuminate\\Contracts\\Debug\\ExceptionHandler;\n\nfunction probe(): void\n{\n    \\PHPStan\\dumpType(app(ExceptionHandler::class));\n    app(ExceptionHandler::class)->renderable(fn (): string => 'down');\n}\n",
        )
        .unwrap();
        let mut parameters = Array::new();
        parameters.set(Key::from("level"), Parameter::Str("6".into()));
        parameters.set(Key::from("noModelMake"), Parameter::Bool(true));
        parameters.set(
            Key::from("fileExtensions"),
            Parameter::Array(Array::list([Parameter::str("php")])),
        );
        let mut project = Project::from_config(&root, &parameters);
        project.analysed = vec![root.join("app/Probe.php")];
        project.scanned = vec![root.join("laravel.php"), framework.join("Application.php")];
        let got: Vec<_> = (run(&project).unwrap().into_iter())
            .map(|e| (e.line, e.identifier, e.message))
            .collect();
        std::fs::remove_dir_all(&root).unwrap();
        got
    };
    let dumped = |class: &str| {
        vec![(
            7,
            "phpstan.dumpType".to_string(),
            format!("Dumped type: {class}"),
        )]
    };
    assert_eq!(
        analyse(false),
        dumped("Illuminate\\Foundation\\Exceptions\\Handler")
    );
    assert_eq!(
        analyse(true),
        dumped("NunoMaduro\\Collision\\Adapters\\Laravel\\ExceptionHandler")
    );
}

/// Larastan asks the booted container for the kernel contracts: an app's `Application::configure()` calls
/// ApplicationBuilder::withKernels(), which binds the framework's kernels, and the Testbench skeleton binds
/// Testbench's. A contract nothing binds stays the contract. PHPStan 2.4.0 with Larastan 3.16.0 in a Laravel 13.46.0
/// app, and in a package with Testbench 11, dumps these types and reports the one undefined method.
#[test]
fn container_kernels() {
    let analyse = |testbench: bool| {
        let root = std::env::temp_dir().join(format!(
            "pun-container-kernels-{testbench}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let app = if testbench {
            root.join("vendor/orchestra/testbench-core/laravel")
        } else {
            root.clone()
        };
        let framework = root.join("vendor/laravel/framework/src/Illuminate/Foundation");
        for dir in [&framework, &app.join("bootstrap"), &root.join("src")] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(
            framework.join("Application.php"),
            "<?php\n\nnamespace Illuminate\\Foundation;\n\nclass Application\n{\n    const VERSION = '13.46.0';\n}\n",
        )
        .unwrap();
        std::fs::write(
            app.join("bootstrap/app.php"),
            if testbench {
                "<?php\n\nreturn Application::create(basePath: $config['laravel']);\n"
            } else {
                "<?php\n\nreturn Application::configure(basePath: dirname(__DIR__))->create();\n"
            },
        )
        .unwrap();
        std::fs::write(
            root.join("laravel.php"),
            "<?php\n\nnamespace Illuminate\\Contracts\\Http {\n    interface Kernel {}\n}\n\nnamespace Illuminate\\Contracts\\Console {\n    interface Kernel {}\n}\n\nnamespace Illuminate\\Contracts\\Support {\n    interface Arrayable {}\n}\n\nnamespace Illuminate\\Foundation\\Http {\n    class Kernel implements \\Illuminate\\Contracts\\Http\\Kernel\n    {\n        public function addToMiddlewarePriorityBefore($before, $middleware): static\n        {\n            return $this;\n        }\n    }\n}\n\nnamespace Illuminate\\Foundation\\Console {\n    class Kernel implements \\Illuminate\\Contracts\\Console\\Kernel {}\n}\n\nnamespace Orchestra\\Testbench\\Http {\n    final class Kernel extends \\Illuminate\\Foundation\\Http\\Kernel {}\n}\n\nnamespace Orchestra\\Testbench\\Console {\n    final class Kernel extends \\Illuminate\\Foundation\\Console\\Kernel {}\n}\n\nnamespace {\n    function app($abstract = null, array $parameters = []) {}\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("src/Probe.php"),
            "<?php\n\nuse Illuminate\\Contracts\\Console\\Kernel as ConsoleKernel;\nuse Illuminate\\Contracts\\Http\\Kernel;\nuse Illuminate\\Contracts\\Support\\Arrayable;\n\nfunction probe(): void\n{\n    \\PHPStan\\dumpType(app(Kernel::class));\n    \\PHPStan\\dumpType(app(ConsoleKernel::class));\n    \\PHPStan\\dumpType(app(Arrayable::class));\n    app(Kernel::class)->addToMiddlewarePriorityBefore('a', 'b');\n    app(Kernel::class)->nope();\n}\n",
        )
        .unwrap();
        let mut parameters = Array::new();
        parameters.set(Key::from("level"), Parameter::Int(6));
        parameters.set(Key::from("noModelMake"), Parameter::Bool(true));
        parameters.set(
            Key::from("fileExtensions"),
            Parameter::Array(Array::list([Parameter::str("php")])),
        );
        let mut project = Project::from_config(&root, &parameters);
        project.analysed = vec![root.join("src/Probe.php")];
        project.scanned = vec![root.join("laravel.php"), framework.join("Application.php")];
        let got: Vec<_> = (run(&project).unwrap().into_iter())
            .map(|e| (e.line, e.identifier, e.message))
            .collect();
        std::fs::remove_dir_all(&root).unwrap();
        got
    };
    let expected = |namespace: &str| {
        vec![
            (
                9,
                "phpstan.dumpType".to_string(),
                format!("Dumped type: {namespace}\\Http\\Kernel"),
            ),
            (
                10,
                "phpstan.dumpType".to_string(),
                format!("Dumped type: {namespace}\\Console\\Kernel"),
            ),
            (
                11,
                "phpstan.dumpType".to_string(),
                "Dumped type: Illuminate\\Contracts\\Support\\Arrayable".to_string(),
            ),
            (
                13,
                "method.notFound".to_string(),
                format!("Call to an undefined method {namespace}\\Http\\Kernel::nope()."),
            ),
        ]
    };
    assert_eq!(analyse(false), expected("Illuminate\\Foundation"));
    assert_eq!(analyse(true), expected("Orchestra\\Testbench"));
}

/// A package analysed from its own root: Larastan boots the Testbench skeleton, whose config/auth.php reads
/// `AUTH_MODEL`, which testbench.yaml's `env` sets (`auth()` resolved through the core aliases of the larastan-app
/// fixture's Application.php). PHPStan 2.4.0 with Larastan 3.16.0 and Testbench 11 in a Laravel 13.45.0 package dumps `Acme\Widget\Tests\Fixtures\User|null` with the variable, and without it
/// `Illuminate\Foundation\Auth\User|null` and the undefined method.
#[test]
fn testbench_auth_model() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/larastan-app");
    let analyse = |env: bool| {
        let root =
            std::env::temp_dir().join(format!("pun-testbench-auth-{env}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let skeleton = root.join("vendor/orchestra/testbench-core/laravel");
        let framework = root.join("vendor/laravel/framework/src/Illuminate/Foundation");
        for dir in [
            framework.clone(),
            skeleton.join("bootstrap"),
            skeleton.join("config"),
            root.join("src"),
            root.join("tests/Fixtures"),
        ] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::copy(
            fixture.join("vendor/laravel/framework/src/Illuminate/Foundation/Application.php"),
            framework.join("Application.php"),
        )
        .unwrap();
        std::fs::write(skeleton.join("bootstrap/app.php"), "<?php\n").unwrap();
        std::fs::write(
            skeleton.join("config/auth.php"),
            "<?php\n\nreturn [\n    'defaults' => [\n        'guard' => env('AUTH_GUARD', 'web'),\n    ],\n    'guards' => [\n        'web' => [\n            'driver' => 'session',\n            'provider' => 'users',\n        ],\n    ],\n    'providers' => [\n        'users' => [\n            'driver' => 'eloquent',\n            'model' => env('AUTH_MODEL', Illuminate\\Foundation\\Auth\\User::class),\n        ],\n    ],\n];\n",
        )
        .unwrap();
        let yaml = if env {
            "providers:\n  - Acme\\Widget\\WidgetServiceProvider\nenv:\n  - AUTH_MODEL='Acme\\Widget\\Tests\\Fixtures\\User'\n"
        } else {
            "providers:\n  - Acme\\Widget\\WidgetServiceProvider\n"
        };
        std::fs::write(root.join("testbench.yaml"), yaml).unwrap();
        std::fs::write(
            root.join("tests/Fixtures/User.php"),
            "<?php\n\nnamespace Acme\\Widget\\Tests\\Fixtures;\n\nfinal class User extends \\Illuminate\\Foundation\\Auth\\User\n{\n    public function isEditor(): bool\n    {\n        return true;\n    }\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("src/Greeting.php"),
            "<?php\n\nnamespace Acme\\Widget;\n\nfunction probe(): ?bool\n{\n    \\PHPStan\\dumpType(auth()->user());\n    return auth()->user()?->isEditor();\n}\n",
        )
        .unwrap();
        let mut parameters = Array::new();
        parameters.set(Key::from("level"), Parameter::Int(6));
        parameters.set(Key::from("noModelMake"), Parameter::Bool(true));
        parameters.set(
            Key::from("fileExtensions"),
            Parameter::Array(Array::list([Parameter::str("php")])),
        );
        let mut project = Project::from_config(&root, &parameters);
        project.analysed = vec![
            root.join("src/Greeting.php"),
            root.join("tests/Fixtures/User.php"),
        ];
        project.scanned = vec![
            fixture.join("laravel.php"),
            framework.join("Application.php"),
        ];
        let got: Vec<_> = (run(&project).unwrap().into_iter())
            .map(|e| (e.line, e.identifier, e.message))
            .collect();
        std::fs::remove_dir_all(&root).unwrap();
        got
    };
    assert_eq!(
        analyse(true),
        [(
            7,
            "phpstan.dumpType".to_string(),
            "Dumped type: Acme\\Widget\\Tests\\Fixtures\\User|null".to_string()
        )]
    );
    assert_eq!(
        analyse(false),
        [
            (
                7,
                "phpstan.dumpType".to_string(),
                "Dumped type: Illuminate\\Foundation\\Auth\\User|null".to_string()
            ),
            (
                8,
                "method.notFound".to_string(),
                "Call to an undefined method Illuminate\\Foundation\\Auth\\User::isEditor()."
                    .to_string()
            )
        ]
    );
}

/// A package's Testbench skeleton reads the package's own `vendor/`, which Larastan's ApplicationResolver links to
/// `<skeleton>/vendor` before it boots, so the result must not depend on that link existing yet (a fresh install).
/// `$app['config']` in an untyped override of Testbench's `defineEnvironment()` resolves through the core aliases of
/// the framework's Application.php. PHPStan 2.4.0 with Larastan 3.16.0 and Testbench 10 in a Laravel 12.77.0 package,
/// with the link deleted, dumps `Illuminate\Config\Repository` and reports the undefined method, not
/// `Cannot call method set() on mixed.`
#[test]
fn testbench_vendor_without_skeleton_link() {
    let root = std::env::temp_dir().join(format!("pun-testbench-vendor-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let skeleton = root.join("vendor/orchestra/testbench-core/laravel");
    let framework = root.join("vendor/laravel/framework/src/Illuminate/Foundation");
    for dir in [
        framework.clone(),
        skeleton.join("bootstrap"),
        root.join("src"),
    ] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(skeleton.join("bootstrap/app.php"), "<?php\n").unwrap();
    std::fs::write(
        framework.join("Application.php"),
        "<?php\n\nnamespace Illuminate\\Foundation;\n\nclass Application extends \\Illuminate\\Container\\Container\n{\n    const VERSION = '12.77.0';\n\n    public function registerCoreContainerAliases()\n    {\n        foreach ([\n            'config' => [\\Illuminate\\Config\\Repository::class, \\Illuminate\\Contracts\\Config\\Repository::class],\n        ] as $key => $aliases) {\n            foreach ($aliases as $alias) {\n                $this->alias($key, $alias);\n            }\n        }\n    }\n}\n",
    )
    .unwrap();
    std::fs::write(
        root.join("testbench.php"),
        "<?php\n\nnamespace Illuminate\\Contracts\\Container {\n    interface Container {}\n}\n\nnamespace Illuminate\\Container {\n    /** @implements \\ArrayAccess<string, mixed> */\n    class Container implements \\ArrayAccess, \\Illuminate\\Contracts\\Container\\Container\n    {\n        public function offsetExists($key): bool {}\n\n        public function offsetGet($key): mixed {}\n\n        public function offsetSet($key, $value): void {}\n\n        public function offsetUnset($key): void {}\n    }\n}\n\nnamespace Illuminate\\Contracts\\Config {\n    interface Repository\n    {\n        /** @return void */\n        public function set(array|string $key, mixed $value = null);\n    }\n}\n\nnamespace Illuminate\\Config {\n    class Repository implements \\Illuminate\\Contracts\\Config\\Repository\n    {\n        /** @return void */\n        public function set(array|string $key, mixed $value = null) {}\n    }\n}\n\nnamespace Orchestra\\Testbench {\n    abstract class TestCase\n    {\n        /**\n         * @param  \\Illuminate\\Foundation\\Application  $app\n         * @return void\n         */\n        protected function defineEnvironment($app) {}\n    }\n}\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src/Probe.php"),
        "<?php\n\nnamespace Acme\\Widget;\n\nabstract class Probe extends \\Orchestra\\Testbench\\TestCase\n{\n    protected function defineEnvironment($app): void\n    {\n        $app['config']->set('database.default', 'testing');\n        \\PHPStan\\dumpType($app['config']);\n        $app['config']->missing();\n    }\n}\n",
    )
    .unwrap();
    let mut parameters = Array::new();
    parameters.set(Key::from("level"), Parameter::Str("max".into()));
    parameters.set(Key::from("noModelMake"), Parameter::Bool(true));
    let mut project = Project::from_config(&root, &parameters);
    project.analysed = vec![root.join("src/Probe.php")];
    project.scanned = vec![
        root.join("testbench.php"),
        framework.join("Application.php"),
    ];
    let got: Vec<_> = (run(&project).unwrap().into_iter())
        .map(|e| (e.line, e.identifier, e.message))
        .collect();
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(
        got,
        [
            (
                10,
                "phpstan.dumpType".to_string(),
                "Dumped type: Illuminate\\Config\\Repository".to_string()
            ),
            (
                11,
                "method.notFound".to_string(),
                "Call to an undefined method Illuminate\\Config\\Repository::missing()."
                    .to_string()
            )
        ]
    );
}
