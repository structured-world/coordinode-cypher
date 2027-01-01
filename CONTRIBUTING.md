# Contributing to CoordiNode Cypher

The Rust crate and the WebAssembly editor use one parser. Test changes with
both consumers, including the examples in `tests/dialect.tsv`.

## Setup and checks

Install stable Rust with rustup, cargo-nextest and Node.js 24 or newer.
Install the matching wasm-bindgen CLI as described in
[Development](README.md#development). Run these commands from the repository root.

```sh
rustup component add rustfmt clippy
rustup target add thumbv7em-none-eabihf wasm32-unknown-unknown
```

If you change `src/cypher/cypher.pest`, regenerate the parser and commit the
generated source with the grammar.

```sh
cargo run --locked --manifest-path tools/pest-codegen/Cargo.toml
```

Check the generated parser before running tests. The bare-metal build
checks that the library works without the standard library.

```sh
cargo run --locked --manifest-path tools/pest-codegen/Cargo.toml -- --check
cargo fmt --check
cargo fmt --manifest-path web/Cargo.toml --check
cargo check --locked --no-default-features --target thumbv7em-none-eabihf
cargo clippy --locked --all-targets -- -D warnings
cargo nextest run --locked
cargo test --locked --doc
cargo package --locked
npm run check
npm run pack:editor
```

## Pull requests

Open an issue for the change, then branch from the latest `main`. Describe
the observable behavior, link the issue and include your test results.
Use a [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/)
title such as `fix: preserve quoted property names`. For an incompatible
change, mark the title with `!` and explain the migration in a
`BREAKING CHANGE:` footer in the pull request body.

We squash each pull request into one commit using its title and body.
Keep the branch up to date, address review discussions and check that
`language`, `CodeQL` and `CLA` pass.

## Contributor License Agreement (CLA)

Before a first pull request can be merged, you sign the Structured World
Contributor License Agreement once, at <https://sw.foundation/cla>. It covers
every repository of the organisation and takes a minute: sign in with GitHub,
confirm your e-mail address, sign. The `CLA` status on your pull request then
turns green by itself.

You keep the copyright in your contribution. If you contribute as part of your
job, your employer may also need to sign the corporate agreement. The page
above explains when.

## Security

Follow the [security policy](SECURITY.md) to report security issues privately.
