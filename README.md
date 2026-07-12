# fuel-indexer-ng

`fuel-indexer-ng` is a prototype for a lighter Fuel blockchain indexer.

The original Fuel indexer let developers write Rust handlers that were expanded
by procedural macros into large WASM modules. This repository explores a
different direction: write indexers directly in Sway, execute them in the Fuel
VM, and expose host-side capabilities through the VM's `ECALL` instruction.

The central idea is that blockchain data already has a rich algebraic shape:
blocks contain transactions, transactions contain receipts, receipts and Sway
types are represented as structs, enums, options, and arrays. This prototype
decodes those values into a Rust algebraic data type (ADT) representation and
uses the visitor pattern to translate that tree into SQL Common Table
Expressions (CTEs). That allows complex nested values to be inserted into
Postgres as a single statement, without coordinating an application-level
transaction across many imperative inserts.

## Status

This is a research prototype, not a production indexer service.

The repository demonstrates the core architecture:

- Sway indexer scripts that call host functions such as `save`, `load`, and
  `print_any`
- a Rust host that embeds the Fuel VM and handles `ECALL` operations
- ABI-driven SQL table generation
- ADT-to-SQL persistence using visitors and CTEs
- early Prisma schema generation from the same visited data model

Several parts are intentionally incomplete, including generalized filters,
full `Vec<T>` support, production error handling, migrations, and packaging.

## How It Works

1. A Sway indexer script receives typed blockchain data.
2. The script calls helper functions from `sway/libraries/ecal-lib`.
3. Those helpers issue Fuel VM `ECALL` instructions.
4. The Rust host intercepts each call through `IndexerEcal`.
5. `save` decodes VM memory using the script ABI and converts the value into a
   `SwayValue` tree.
6. Visitors walk the tree to generate table schemas, debug output, Prisma
   models, or SQL CTE insert statements.
7. The generated SQL persists nested structs, enums, and arrays into Postgres.

See [docs/architecture.md](docs/architecture.md) for more detail.

## Repository Layout

- `src/main.rs` - prototype runner for the block indexer flow
- `src/ecal/` - host implementations of `save`, `load`, `type_id`, and print
  ECALLs
- `src/visitor/` - generic visitors over decoded Sway values
- `src/sql/` - SQL table generation from Fuel ABI type declarations
- `src/prisma.rs` - experimental Prisma schema generation
- `src/types.rs` - conversions from Fuel client types into Sway-compatible
  types
- `sway/libraries/ecal-lib/` - Sway helper library exposing host calls
- `sway/libraries/indexer/` - Sway representations of Fuel block, transaction,
  input, output, and receipt types
- `sway/scripts/block-indexer/` - minimal Sway indexer script for blocks
- `prisma/` - generated Prisma experiment and TypeScript scaffolding

## Example Sway Indexer

```sway
script;

use ecal_lib::TypeName;

impl TypeName for indexer::FuelBlock {
    fn type_name() -> str {
        "struct FuelBlock"
    }
}

fn main(block: indexer::FuelBlock) {
    ecal_lib::print_any(block);
    ecal_lib::save(block);
}
```

The Sway code stays small. The Rust host handles VM execution, ABI decoding,
type lookup, SQL generation, and database writes.

## Requirements

- Rust toolchain
- Fuel toolchain with `forc`
- Postgres running locally at `postgresql://postgres:postgres@localhost`
- Local Prisma engine source checkout at `../prisma-engines`

The last requirement comes from the current `Cargo.toml`, which depends on
local Prisma crates:

- `../prisma-engines/schema-engine/datamodel-renderer`
- `../prisma-engines/psl/psl`

That dependency is part of the prototype and should be removed or vendored
before this becomes easy for others to build.

## Building Sway Scripts

Build the Sway scripts with `forc` from their package directories:

```sh
cd sway/scripts/block-indexer
forc build
```

The Rust runner expects compiled artifacts under paths such as:

```text
sway/scripts/block-indexer/out/debug/block-indexer.bin
sway/scripts/block-indexer/out/debug/block-indexer-abi.json
```

## Running

Start Postgres locally, build the required Sway script, then run:

```sh
cargo run
```

The current runner connects to `beta-5.fuel.network`, starts near the latest
indexed `FuelBlock` height in Postgres, streams blocks, encodes them as Sway
values, and executes the `block-indexer` script inside the Fuel VM.

## Design Notes

The prototype intentionally moves complexity out of user-written indexers.
Instead of generating large Rust/WASM modules, it lets Sway act as the indexing
language and treats the Rust process as a host runtime.

The most important experiment is the visitor-based translation from nested ADTs
to SQL CTEs. A decoded struct or enum tree can be persisted as one
compositional SQL statement where each CTE returns an ID that later CTEs can
reference. This is a cleaner fit for nested blockchain values than issuing many
imperative inserts manually, and it avoids needing to model persistence as an
application-level transaction.

The same visitor structure can also target schema generation. In this
prototype, `src/prisma.rs` explores emitting Prisma models from the decoded ABI
data model, which would let the project reuse Prisma's ecosystem for query
tooling, GraphQL, and frontend-facing APIs instead of hand-writing that layer.

## Limitations

- `load` is proof-of-concept and does not yet implement meaningful filters.
- Several Sway and ABI types are still marked `unimplemented!`.
- Arrays are supported only in specific shapes used by the examples.
- Runtime configuration is hard-coded in `src/main.rs`.
- The project currently depends on local Prisma engine paths.
- There is no CI, release process, or migration workflow yet.
