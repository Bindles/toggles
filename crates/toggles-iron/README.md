# toggles-iron

The [iron](https://crates.io/crates/iron) adapter for
[`toggles`](https://github.com/Bindles/toggles).

iron's `Application` has fixed fields and no extension map. The adapter keeps
one process-wide flag source instead. Install it once at startup, then read
flags in any controller.

Part of [#rustports](https://github.com/Bindles/bindles#rust-ports).

- [Install](#install)
- [Use](#use)
- [Actor](#actor)
- [Admin](#admin)
- [Why a global](#why-a-global)
- [Tests](#tests)
- [Limits](#limits)

## Install

```toml
[dependencies]
toggles = { git = "https://github.com/Bindles/toggles" }
toggles-iron = { git = "https://github.com/Bindles/toggles" }
iron = "0.6"
```

Not on crates.io yet. Use the git dependency above. This crate will stay on
git after the other crates publish: its name depends on `iron` from git, so it
keeps `publish = false`. See the
[release checklist](https://github.com/Bindles/bindles/blob/main/RELEASE.md).

## Use

```rust
use toggles::Toggles;

fn main() {
    let flags = Toggles::in_memory();
    toggles_iron::install(flags).expect("first install");
}
```

`install` takes any `Toggles<S>` where the store is `Store + 'static`. The
second call returns `InstallError::AlreadyInstalled`; the first wins.

In a controller:

```rust
async fn handler(ctx: &iron::controller::Context) -> Result<iron::Response, iron::Error> {
    if toggles_iron::enabled(ctx, "new-checkout").await? {
        // New path.
    } else {
        // Old path.
    }
    // ...
}
```

| Situation | Answer |
|---|---|
| Flag on | `Ok(true)`. |
| Flag off | `Ok(false)`. |
| No source installed | `Ok(false)`. |
| Store error | `Err(toggles::Error)`. |

No source means off. A forgotten install hides a feature; it never shows one by
accident.

## Actor

The actor is the session user. `enabled` awaits `Context::current_user` and
uses the user id. An anonymous request has no actor, so:

- The boolean gate still applies.
- An actor gate never applies.
- A percentage gate never applies.

Use the boolean gate for a public feature. Use the actor or percentage gate
only for signed-in users.

## Admin

Mount the JSON admin router beside the iron routes. `mount_admin` needs the
same `Toggles` value that was installed, so keep a clone before `install`:

```rust
let flags = Toggles::in_memory();
let admin_flags = flags.clone();
toggles_iron::install(flags).expect("first install");
toggles_iron::mount_admin(
    &mut app,
    toggles_admin::Admin::new(admin_flags, toggles_admin::Auth::Bearer("change-me".into())),
);
```

The admin router is a plain axum router; iron serves it as a mounted app.

## Why a global

iron's `Application` does not carry per-app state that a middleware can read,
and a flag check needs the source before a handler runs. A `OnceLock` gives one
source per process:

- No locking on the read path after install.
- No lifetime parameters in controllers.
- Tests can install once and share.

The cost: two applications in one process cannot have different flag sources.
If you need that, use `Toggles` directly in each controller and skip this
crate.

## Tests

```sh
cargo test -p toggles-iron
```

The tests install a source once, then check:

- a boolean flag is on for an anonymous context.
- an unknown flag is off.
- the second install returns `AlreadyInstalled`.
- `source()` is `Some` after install.

The install is process-wide, so the tests run in one binary and share it.

## Limits

- One source per process.
- The actor comes from the iron session only.
- No middleware; call `enabled` in the controller.
- iron 0.6 only.

## License

MIT.
