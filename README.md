# CoordiNode Cypher

A Rust parser and a WebAssembly editor library for the CoordiNode dialect of Cypher.
Both use the same grammar, typed syntax tree, built-in function catalog and static
scope analysis. They run locally without a database connection.

## Rust

```sh
cargo add coordinode-cypher
```

```rust
use coordinode_cypher::{analyze, parse};

let query = parse("MATCH (n:Return) RETURN n.order AS label")?;
assert!(analyze(&query, None).is_empty());
# Ok::<(), coordinode_cypher::ParseError>(())
```

Use `cypher::parser::parse_with_syntax` to collect source spans in UTF-8 bytes
during the same parse. Pass a `cypher::SchemaProvider` to `analyze` for static
schema checks. Disable default features for targets with only `core` and
`alloc`. This uses ordered collections in place of the standard hash tables.
The parser is recursive. Bound input and nesting for the available stack.

## JavaScript and TypeScript

```sh
npm install @structured-world/coordinode-cypher
```

```js
import { check, complete, format } from "@structured-world/coordinode-cypher";

const schema = {
  labels: [{ name: "Team", properties: ["name"] }],
  relationships: [],
};
const draft = "MATCH (a:Team) WITH a AS t RETURN t.";
console.log(complete(draft, draft.length, schema).options);
console.log(check("MATCH (n) RETURN missing").diagnostics);
console.log(format("match (n) return recordVersion(n)"));
```

Load the ESM package in a worker. It embeds WebAssembly and requires a policy
that permits WebAssembly compilation. Offsets count UTF-16 code units.
Pass the current schema and procedure signatures for property, CALL and YIELD
completion. The editor limits analysis to 32,768 code units, 32 open delimiters
and 2,048 tokens. Formatting rejects changes that alter the parsed AST.

The host owns the live catalog, authorization, write classification, planning
and execution. A successful parse grants no permissions.

## Development

Use stable Rust, cargo-nextest and Node.js 24 or newer. After editing
`src/cypher/cypher.pest`, regenerate and commit the parser.

```sh
cargo run --locked --manifest-path tools/pest-codegen/Cargo.toml
cargo run --locked --manifest-path tools/pest-codegen/Cargo.toml -- --check
cargo nextest run --locked
cargo test --locked --doc
rustup target add thumbv7em-none-eabihf wasm32-unknown-unknown
cargo check --locked --no-default-features --target thumbv7em-none-eabihf
npm run setup:wasm
npm run check
npm run pack:editor
```

`npm run setup:wasm` installs the CLI matching the web crate's `wasm-bindgen`
version in `Cargo.lock`. Run it again after updating that dependency.
The native and web suites consume the same examples in `tests/dialect.tsv`.
The parser generator is a separate development tool. Consumers compile the
generated source against the pest runtime.

## Rust and npm releases

The public Rust crate sets the version for both registries. The editor build
reads the linked parser version from Cargo metadata and generates the npm
manifest in `web/target/npm`. The root npm project is private. Run
`npm run pack:editor` to create the distributable archive in `web/target`.

On main, release-plz prepares a pull request with the version, shared Cargo
lockfile and changelog. CI tests the native parser, the alloc-only build and
a clean installation of the packed editor. Review the API changes in both
packages before merging the release PR.

After that merge, the workflow publishes the Rust crate to crates.io and
creates the GitHub release and `v` tag. Once the tag points to the tested
commit, it publishes the verified editor archive to npm at the same version.
Both trusted publishers use `release-plz.yml` and the GitHub environment
`release` restricted to main. Only the publication jobs request OIDC identities.

The registries publish separately. If npm fails after the Rust release, rerun
the failed npm job from the original run to reuse its archive. An existing npm
version counts as complete only if the archive integrity matches. Investigate
any mismatch before preparing a new release.

## Funding

[Donate to Structured World](https://sw.foundation/donate?repo=structured-world%2Fcoordinode-cypher)
to support open source development.

## License

[Apache-2.0](LICENSE). See [NOTICE](NOTICE) for origin and scope. The web
package includes dependency notices in `dist/NOTICE`.

Contributions are accepted under the [Structured World Contributor License Agreement](https://sw.foundation/cla).
See [CONTRIBUTING.md](CONTRIBUTING.md).
