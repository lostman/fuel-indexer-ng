# Architecture

`fuel-indexer-ng` is built around one architectural question:

Can Fuel indexers be written as small Sway programs instead of Rust-generated
WASM modules?

The prototype answers that by embedding the Fuel VM in a Rust host and using
the VM's `ECALL` instruction as the boundary between indexer code and host
services.

## Components

### Sway indexer scripts

Sway scripts live under `sway/scripts/`.

The main example is `sway/scripts/block-indexer/src/main.sw`, which receives an
`indexer::FuelBlock` value and calls:

- `ecal_lib::print_any(block)`
- `ecal_lib::save(block)`

The indexer author works in Sway and does not need to write Rust persistence
code.

### Sway host-call library

`sway/libraries/ecal-lib/src/lib.sw` exposes a small API over raw `ECALL`
instructions:

- `save<T>(t: T)`
- `load<T>(filter: Filter<T>) -> T`
- `type_id(input: str) -> u64`
- `print_any<T>(t: T)`

The library packages type IDs, memory addresses, and value sizes into arguments
that the Rust host can decode.

### Rust VM host

`src/main.rs` builds a Fuel script transaction and executes it through an
interpreter configured with `IndexerEcal`.

`src/ecal/mod.rs` implements `fuel_vm::interpreter::EcalHandler` and dispatches
ECALL numbers:

- `3` -> save
- `4` -> load
- `7` -> type ID lookup
- `8` -> print decoded value

### ABI model

`src/abi.rs` parses Sway ABI JSON into a compact lookup structure:

- type name to type ID
- type ID to ABI type declaration
- type ID to `ParamType`
- logged type ID to type ID

The host uses this ABI data to decode VM memory and generate database/schema
representations.

### Sway value tree

`src/visitor/mod.rs` defines `SwayValue`, an algebraic representation of
decoded Sway data:

- base values
- structs
- enums
- tuples
- arrays
- vectors

Visitors operate over this tree to keep decoding, formatting, persistence, and
schema generation separate. That visitor layer is the core abstraction: once a
Sway value has been decoded into an ADT, different visitors can turn the same
shape into SQL insert graphs, table definitions, debug output, or Prisma
models.

## ADT To SQL

`src/visitor/db_save.rs` contains the core persistence experiment: translating
Rust ADTs into SQL Common Table Expressions using a visitor over `SwayValue`.

When `ecal_lib::save(value)` is called, the Rust host:

1. reads the type ID, memory address, and size from VM memory
2. decodes the bytes using the Sway ABI
3. converts the decoded tokens into a `SwayValue`
4. walks the value with `SaveStmtBuilder`
5. emits one SQL `WITH` statement containing dependent inserts

Nested structs and enum variants become CTE bindings. Parent records refer to
child records by selecting returned IDs from earlier CTEs. Arrays use generated
join-table insert CTEs.

This makes persistence declarative: the dependency graph is encoded directly in
the SQL statement instead of in a sequence of manually coordinated inserts. The
result is that a complex algebraic value can be persisted with one statement,
without requiring the Rust application to manage a transaction that spans every
child row, enum variant, and join-table entry.

## SQL Schema Generation

`src/sql/sql_table_builder.rs` generates `CREATE TABLE` statements from ABI
type declarations.

The mapper handles:

- Sway structs as tables
- Sway enums as variant-reference tables
- primitive integer and boolean columns
- `b256` and large integer values as text-like columns
- nested structs as foreign-key ID columns
- selected array shapes as join tables

This is intentionally prototype-level but establishes the ABI-to-relational
mapping.

## Prisma Direction

`src/prisma.rs` experiments with generating Prisma models from the same ABI
metadata and ADT visitor approach.

The intended direction is:

1. Sway ABI defines data shape.
2. Rust decodes values into `SwayValue`.
3. Visitors derive SQL CTE inserts and Prisma schema from that shape.
4. Prisma can provide application-level query tooling.
5. GraphQL or other APIs can be generated from existing ecosystem tools rather
   than handwritten in the indexer.

## Data Flow

```text
Fuel node
  -> Rust block stream
  -> Fuel/Sway type conversion
  -> ABI-encoded script input
  -> Fuel VM running Sway indexer
  -> ECALL save/load/type_id/print
  -> Rust host decoder
  -> SwayValue visitor
  -> SQL schema, CTE statements, and Prisma models
  -> Postgres
```

## Why This Exists

The previous Fuel indexer design was powerful but heavy. It attempted to own
the full stack: Rust proc macros, WASM generation, schema handling, GraphQL,
database storage, deployment, and service orchestration.

This prototype tests a narrower thesis: if the Fuel ecosystem already has a VM
and a smart-contract language, then indexers may be simpler as Sway programs
with host calls than as Rust programs expanded into large generated modules.
