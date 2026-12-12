# axum demo

A small app that shows the `toggles` crates together:

- `/` is always on.
- `/beta` sits behind the `beta` flag and answers `404` until it is enabled
  for the visitor.
- `/toggles` is the JSON admin API, behind `Bearer demo-token`.

The flag starts with one actor gate (`demo-user`), so it exists and the admin
`PUT` has something to replace. Anonymous visitors still get `404`. The flags
live in memory, so a restart clears them.

## Run it

```sh
cargo run -p axum-demo
```

From the workspace root, or:

```sh
cd examples/axum-demo
cargo run
```

Open <http://127.0.0.1:3000>. The home page has the two curl calls.

## Turn the flag on

```sh
curl -i -X PUT http://127.0.0.1:3000/toggles/beta \
  -H 'authorization: Bearer demo-token' \
  -H 'content-type: application/json' \
  -d '{"boolean":true}'
```

`200 OK` with the new gates. Reload `/beta`: it answers `200`.

## Turn it off

```sh
curl -i -X DELETE http://127.0.0.1:3000/toggles/beta \
  -H 'authorization: Bearer demo-token'
```

`204 No Content`. `/beta` answers `404` again. `DELETE` removes the flag; a
second `DELETE` is still `204`.

## Read the flags

```sh
curl -s http://127.0.0.1:3000/toggles \
  -H 'authorization: Bearer demo-token'
```

```json
{"flags":[{"name":"beta","enabled":true,"gates":{"boolean":true}}]}
```

Without the token the answer is `401`.

## A percentage rollout

```sh
curl -i -X PUT http://127.0.0.1:3000/toggles/beta \
  -H 'authorization: Bearer demo-token' \
  -H 'content-type: application/json' \
  -d '{"percentage":50,"actors":["user-7"]}'
```

Then call `/beta` with an actor header:

```sh
curl -i -H 'x-toggle-actor: user-7' http://127.0.0.1:3000/beta   # 200
curl -i http://127.0.0.1:3000/beta                              # 404
```

An anonymous request has no actor, so a percentage or actor gate does not pass
it. Only the boolean gate opens `/beta` to everyone.

## Test it

```sh
cargo test -p axum-demo
```

The test builds the same app, checks `/beta` is `404`, turns the flag on through
the admin route, checks `/beta` is `200`, then removes the flag.

## Notes

- `demo-token` is a demo value. A real app reads its token from the environment.
- The admin router is not behind the flag. If it were, the flag could never be
  turned on.
- `MemoryStore` means one process. For more than one, use `toggles-sqlx`.
- The demo has no CSS on purpose: it is a wiring example, not a UI.

## Files

| File | What it shows |
|---|---|
| `src/lib.rs` | `app()` and the flag layer. |
| `src/main.rs` | Bind and serve. |
| `tests/` | The end-to-end flag flow. |
