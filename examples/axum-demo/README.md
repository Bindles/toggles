# axum demo

A small app that shows the `toggles` crates together. `/beta` sits behind the
`beta` flag, and the JSON admin API is mounted at `/toggles`.

## Run it

```sh
cd work/toggles
cargo run -p axum-demo
```

Open <http://127.0.0.1:3000>. `/beta` answers `404` while the flag is off.

## Turn the flag on

```sh
curl -X PUT http://127.0.0.1:3000/toggles/beta \
  -H 'authorization: Bearer demo-token' \
  -H 'content-type: application/json' \
  -d '{"boolean":true}'
```

Reload `/beta`: it answers `200` now. Turn it off with:

```sh
curl -X DELETE http://127.0.0.1:3000/toggles/beta \
  -H 'authorization: Bearer demo-token'
```

The flags live in memory, so a restart clears them. `demo-token` is a demo
value; a real app reads its token from the environment.

## Test it

```sh
cargo test -p axum-demo
```

The test builds the same app and checks `/beta` before and after `enable`.
