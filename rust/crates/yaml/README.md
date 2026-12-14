# yaml

Rust port of `src/lib/yaml-text.ts`, bridged with napi-rs, over a port of the parts of the `yaml`
package (2.9.1) it uses: parseDocument, toJS, setIn, deleteIn, hasIn, getIn and toString, laid
out as the package is (lexer, parser, compose, nodes, document, edits, stringify).

Not ported, so read as `unsupported: ...`: `%YAML 1.1` documents and the yaml-1.1 tags
(`!!binary`, `!!timestamp`, `!!set`, `!!omap`, `!!pairs`, an explicit `!!merge`), a plain `<<` as a
value (merge.js's Symbol), a map merged into itself, and an alias inside its own anchor. A `<<`
key of a `%YAML 1.1` document merges as merge.js merges it.

## Functions

- `yamlValue` (`src/lib/yaml-text.ts:21`)
- `setYamlText` (`src/lib/yaml-text.ts:27`)
- `yamlText` (`src/lib/yaml-text.ts:53`)

## Kept in TS

- `yamlDocument` (`src/lib/yaml-text.ts:10`): returns the yaml package's Document, which the Rust callers use through the unit's own Document

## Loop

```sh
rust-anything record .   # record what the TS code does
rust-anything build .    # build the napi-rs module
rust-anything diff .     # run the recorded cases against Rust
rust-anything shadow .   # run both in the app, log mismatches
rust-anything gate .     # fmt, clippy, tests, unsafe, API, diff
```
