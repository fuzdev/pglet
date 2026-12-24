# pglet

A small Postgres-compatible-ish database engine in Rust, optimized for size and startup
speed. Read `README.md` first for what it is and its status (early, not safe for real
data).

```bash
npm run check                     # clippy -D warnings + stripped + wasm-features + fmt + docs + check:ts + lint:edges + check:benches + release audit
cargo xtask gates --check         # the gate set, failing if a counter regressed against the baseline (§ The gate runner)
```

`check` needs no Postgres, and runs no Rust test and no SQL fixture. The gate set adds
those, against a live Postgres, and the wasm build and its size. Neither runs `test:web`,
`test:integration:server`, `test:browser`, `test:crash`, `test:binary`, `test:soak` or
`test:power-loss`.

Conventions and standing rules: the
[fuz-stack skill](https://docs.fuz.dev/skills/fuz-stack).

## How the docs are organized

- **`docs/`** has the full version of each rule. Every rule below is summarized here and
  written out in full (mechanism, examples, residuals) in its doc, which is a `docs/` file
  or, for the depth rule and the tooling, a module doc. When a rule changes or a new one
  lands, update **both**: the one-liner here and the body in its doc. Don't let it grow
  into an essay here.
- **`PLAN.md`** is the roadmap. **`docs/compatibility.md`** is per-feature status: a table
  with one line per feature, each linking to its full record. It's the one `docs/` file
  that holds status instead of rules. **`EDGES.md`** is the edge ledger: one stably
  numbered row per known divergence the differential harness doesn't cover. Rules live
  here and in `docs/`; evidence and status live in those three.

Where to read first:

- **Adding or fixing SQL**: the feature's record in `docs/compatibility.md`, its rows in
  `EDGES.md`, and § SQL fixtures below for the Postgres source and the fixture that locks
  it. New SQL also grows the wasm build: run `npm run size:check`. If it goes over, cut or
  ask, because the caps move only by an explicit decision (`TRADEOFFS.md` § Size).
- **`INSERT`**: `docs/insert.md` for column binding, defaults and `SERIAL`.
- **Running anything against Postgres**: `CONTRIBUTING.md` § Before you run the tests. The
  harnesses drop the `public` schema of the database they connect to.
- **Writing a fixture**: `tests/README.md` § Directives.
- **Storage**: `docs/storage.md` for transactions, concurrency, vacuum and recovery;
  `crates/pglet_storage/src/btree/CLAUDE.md` for the on-disk format.
- **A bound parameter's type**: `docs/param_binding.md`. **A column's declared type**:
  `docs/declared_types.md`. Two separate walks compute it, the executor's `expr_type_oid`
  for a simple query and the planner's `Expr::infer_type` for `Describe`, so a change to
  one usually needs the other.
- **The npm package**: `crates/pglet_wasm/npm/README.md` for its API,
  `tests-web/README.md` for its tests and the driver and ORM suites.
- **Size**: `TRADEOFFS.md`, the size/startup decision log. **Benchmarks**:
  `benches/README.md`.
- **A change the npm package's consumers see**: note it under `CHANGELOG.md`'s
  `## Unreleased` (`CONTRIBUTING.md` § Releasing).

## North star: full-but-optional PostgreSQL conformance, proven on real consumers

The long-term aim is **full PostgreSQL conformance, delivered as optional
compile-time-additive layers**. A build carries only the features its consumer needs, so
artifacts stay as small as today's (or smaller) while the feature set grows. pglet isn't a
replacement for upstream PostgreSQL.

**The SQL that real consumers issue comes first.** We never relax the differential bar to
get there. The optional SQL layers aren't built: a new SQL feature goes into every build,
and what sits behind Cargo features is the storage backends, index acceleration and OPFS
(`TRADEOFFS.md` § Modularity).

**Release ordering.** What ships is a **fast test-fixture engine** that spins up faster
than Docker Postgres or pglite. The **embedded backend** is the medium-term goal, gated on
system-of-record maturity and soak confidence (`README.md` § What it's for). One core
serves both. The stripped `--no-default-features` build is for minimum size, not test
speed (§ Build profiles).

**The oracle is PostgreSQL 18.7** (`SERVER_VERSION`), and the fixtures are recorded
against it. The docs and comments that name 18.6 describe behavior 18.7 shares; a
reference that differs between the two minors names 18.7.

## Engine rules

Each heading names the doc that has its rules in full, unless a rule names its own.

### Reading text: `docs/parser.md`, `docs/encoding.md`, `docs/arrays.md`

- **An identifier is folded once, when it's read, and compared exactly after that.** The
  parser ASCII-lowercases an unquoted identifier when it reads it (`lexer::Token::name`,
  and `split_name_literal` for a name literal; the two change together).
- **A string literal is built in the same units as 18.6, and each escape is decoded with
  the grammar 18.6's scanner uses.** A `\xHH` / `\ooo` escape adds a **byte**; everything
  else adds a character's UTF-8.
- **An array literal is parsed with 18.6's array grammar, and each element is converted as
  it's read.** `executor::array_parse` mirrors `ReadArrayToken` and `ReadArrayStr`.
- **Text coming into the engine is validated in the server encoding, through one scan,
  with known exceptions.** `pglet_core::encoding` finds the first NUL or illegal UTF-8
  byte and returns `22021` at every entry point we've checked that uses it. The ones we
  found that skip it are in `docs/encoding.md` § Measured doors that do not reach it
  (`EDGES.md` rows 130, 133).
- **A statement's recursion has two limits: bytes where a walker can fail, levels where it
  can't.** Natively, a fallible walker checks stack bytes at each level (`54001`). The
  parser's depth count limits the infallible walks, and it's the only limit in wasm.
  `crates/pglet_sql/src/depth.rs` and its `stack` module.

### Scope and sub-plans: `docs/scope.md`

- **Parameters and correlated columns bind at eval time. The plan is never mutated to
  bind.** They resolve against an `EvalEnv` frame chain that knows about aliases and
  levels (`planner/correlation.rs`). A qualifier from the evaluating level's own FROM
  clause never reaches the chain: a resolver over a node's output names is given its
  level's FROM names (`SimpleColumns::within_level`).
- **An uncorrelated sub-plan runs once per statement, on first use, and only the planner
  says it is uncorrelated.** The correlation re-walk proves it
  (`Correlation::Uncorrelated` on the expression). Never decide it from what an evaluation
  happened to read. The first run goes under a sealed frame chain, so reading an enclosing
  row is `XX000`, never a value.
- **An `EXISTS` runs what 18.7's `simplify_EXISTS_query` keeps, and its filter stops at
  its first match only where the planner proved the rest unobservable.** 18.7's hashed and
  semi-join plans read every inner row, so a filter that can fail runs over every row. One
  that can't fail stops at its first match, under `EarlyStop::Unobservable`, which the
  correlation re-walk sets on a simplified sub-plan whose filter passes
  `dml_residual_is_certain`'s whitelist. A target list 18.7 drops is dropped here only
  where plan time typed all of it (`exists_list_is_decided`).
- **In a grouping query, the scalar walk reads each aggregate's value by node, and an
  aggregate is only skipped when the branch it's in is decided by its shape alone.** Folds
  18.6 does beyond that keep their aggregates, so a failing aggregate errors instead of
  returning an answer (`EDGES.md` row 89). A dropped aggregate over a column or literal
  still gets its operand's type check, before any group. A node with no computed value is
  refused.
- **A pending set-op column's type is never read.** A side that names an **enclosing**
  level can't be typed while it's being parsed, and the provisional type goes to a list of
  readers we can't enumerate. So the correlated re-walk's result is recorded
  (`SetOpOuterTypes`) and the statement is **parsed again** with it. The returned plan has
  no pending columns; if the re-walk never unified one, the statement is refused.
- **Column references bind at plan time, and the check only refuses a name when it can
  prove it has the whole namespace.** `ColumnScope::check_binding` covers the zero-row and
  post-projection cases the eval chain can't reach. "Whole namespace" is computed, never
  assumed.
- **A FROM name is resolved by what kind of item it is, never by asking the catalog
  first.** A FROM item's effective name *replaces* the namespace entry at its level.
  `expand_qualified_wildcard` is still keyed on the name, which is wrong for an `unnest`
  item.
- **A clause has one namespace, and everything that reads the clause reads that one.**
  `RETURNING`'s namespace is the DML target under its effective name plus its `FROM`
  relations (`returning_relations`). To find its readers, check every site that reads a
  DML plan's `returning` items.
- **A relation's column *names* are one object, and a rename is applied wherever each
  reader reads them.** A CTE's `name(cols)` list travels with the plan through
  `alias_relation_columns`. Both kinds of reference re-derive the names *at execution*.
  The compiler only catches some of the readers.

### Types and coercion: `docs/coercion.md`

- **Correct-or-loud.** A wrong-typed operand, an unsupported type or a malformed value
  errors (`42883`/`0A000`/`42704`/`22P02`) instead of silently coercing or matching zero
  rows. One rulebook (`planner/legality.rs`) feeds both the eval-time checks and the
  DDL-time static checker. A conversion has a **context** as well as a legality: the
  assignment check refuses what 18.6's assignment rule refuses, which is a `pg_cast` pair
  that's explicit-only and a pair with no `pg_cast` row at all.
- **A boolean context resolves its operand to `boolean` where the operand is read, and
  only two things resolve: `boolean` itself and an unresolved literal.** Every other type
  is `42804`.
- **`AND` / `OR` stop at a left operand that decides the result, in every walk we found
  that evaluates them. A path that evaluates operands out of that order hands an operand's
  failure off to a path that keeps the order.** `connective_decided_by` is used by the
  scalar walk, including a grouping query's expressions (the grouping computes a skipped
  operand's aggregates first, as 18.6's `Agg` does, unless the left operand decides by its
  shape alone). The GIN guard, which is evaluated before any row, hands a failure to its
  recheck `Filter`. A NULL left operand decides nothing. `EDGES.md` rows 60 and 172.
- **An `IN` list is converted to 18.6's single-type array form only when every operand's
  type is certain by construction. Otherwise each item is a separate `=`.** Certain means
  a plain base-table column at the list's own level against two or more written constants.
  Converting a list on an inferred type matches rows 18.6 doesn't (`EDGES.md` row 280).
- **A scalar subquery is a *typed* branch of a `COALESCE`/`CASE`/`ARRAY`/`greatest`/
  `least`/`nullif` when its type is resolved, and untyped (deferring unification) when it
  isn't.** Otherwise the readers can't see the branch, and it gets cast to its sibling's
  type: `COALESCE((SELECT 1.25), 2)` would return `1`. "Resolved" means what its column
  references resolve to, a guess when the sub-plan's column is a guess, and not "certain"
  in the next rule's sense. A set of branches the gate can't type keeps per-branch runtime
  types under one declared type, which is a residual, not the design (`EDGES.md` row 152).
- **A type is certain when the coercion pass typed the expression as written, and only one
  place decides that.** The result is recorded on the plan (`ArgCertainty`,
  `CertainTypes`) and read from there. Reading the rewritten form instead treats a guessed
  cast, and the pass's own cast over a branch subquery, as typed. An unknown (a bare
  string, a `NULL`, an undeclared `$N`) takes its fold's target type as a branch. As an
  arithmetic operand, a `$N` takes 18.7's resolution of `unknown op T`
  (`planner/expr.rs`'s `unknown_operand_type`, which parameter inference, the fold-typing
  pass and both declared-type walkers read), never its sibling's type by a cast. A `NULL`
  there is typed so by the two walkers only, and the fold-typing pass leaves its operator
  untyped. A bare string there stays `text` (`EDGES.md` row 262). A bare string compared
  with an aggregate is read as the aggregate's type when that's certain, decided at the
  aggregate's own level and never on the correlated re-run.
- **A canonical type name is split once into base, modifier and array suffix, and each
  part is then handled by the *type*, never by the spelling.** A modifier the type doesn't
  take is **refused** where `typenameTypeMod` refuses it, never dropped, and so is one the
  type's own typmodin refuses (`22023`). A modifier the type does take is kept, clamped to
  the type's maximum, and enforced, element by element under a `[]`.

### Enums: `docs/enums.md`

- **An enum keeps its own type in the checks that decide whether two operands have a
  comparison operator or a common type, and those checks model `typcategory`.** The jsonb
  key/path, `LIKE`-family, `starts_with`, `||` and array-containment rules and the string
  functions still treat an enum as `text`, so they run where 18.6 refuses, and the
  statement writes (`EDGES.md` row 190).
- **An enum's order is its members' positions, as listed in `Schema.enums[name].labels`.**
  It's read through `values_compare_ordered`, whose enum arm is a total order over member
  and non-member labels alike. Equality still compares label bytes, so the order affects
  `< <= > >=`, `ORDER BY`, `MIN`/`MAX` and `GREATEST`/`LEAST`, and also **writes**: a
  `CHECK` over an enum expression and whether a row is in a partial index.
- **The storage index specs follow `Schema.enums` whenever it changes.**
  `IndexSpec::column_enum_orders` is the only copy of a member order that outlives its
  statement, and a member list *can* change under it even when a column's type can't. So
  `Storage::rebuild_index` re-derives it at the two forward DDL sites and after **every
  backward `Schema::restore_from`**, via `enums_moved_by_restore`.
- **An enum's labels are a set.** A repeated `CREATE TYPE … AS ENUM` label gets 18.6's own
  `23505` on `pg_enum_typid_label_index`, after the type name's `42710`. A label is a
  string literal and is never folded.

### DDL and error order: `docs/ddl.md`

- **A `DROP` either drops dependents automatically or refuses. It never silently leaves a
  broken catalog.** One resolver (`executor/dependencies.rs`) re-derives `pg_depend`'s
  edge kinds for `DROP TABLE`, `DROP COLUMN`, `DROP SEQUENCE` and `DROP TYPE`. `DROP TYPE`
  still drops an enum that a column uses (`EDGES.md` row 261, open). A constraint is
  identified by `(table, position)`, never by its name. `ALTER TABLE … DROP CONSTRAINT`
  drops a `FOREIGN KEY` or `CHECK`, which nothing depends on, and refuses a `PRIMARY KEY`
  / `UNIQUE` / `NOT NULL` (`0A000`).
- **A failed DDL statement must leave the catalog untouched.** The autocommit path can't
  undo it, so writing to the catalog and then failing leaves a durable phantom. Everything
  that can fail runs before the first catalog write, and catalog facts the statement
  creates are staged locally. So **where** a check runs matters for correctness.
  "Everything that can fail" includes the statement's own **work** and everything else it
  touches (storage, an index build), not just its checks.
- **A check with no Postgres equivalent error must run after every check that has one.**
  That includes checks that decide a Postgres *success*, like an `IF NOT EXISTS` skip. The
  flip side: a check that does match a Postgres error runs where 18.6 raises it
  (`CREATE UNIQUE INDEX`'s build validation, `23505` inside `index_create`).
- **A check that reads the catalog can't see what the current statement is creating.** For
  every check on the `CREATE TABLE` path, ask: *which of the names this statement creates
  can it not see?* A name the statement will register belongs in the in-flight namespace
  at the point Postgres's own catalog would have it.
- **Which error wins is part of the contract, at three levels:** within an expression,
  between a statement's clauses (with a later tier for the checks 18.6 runs in its
  rewriter), and between protocol phases. Each needs one interleaved walk; running two
  separate whole-tree passes can't reproduce any of them. Adding a check always changes
  statement-level error precedence.
- **Stored expressions are checked at DDL time.** A CHECK, index predicate or index key
  expression is validated up front in one bottom-up walk (binding, static operand typing,
  the boolean-context check, a probe against a representative row), then a stored
  predicate gets the boolean check at its root, plus a **render probe**: every accepted
  persisted expression must deparse, or one table's `DEFAULT` makes the whole database
  undumpable.
- **A stored expression has two renderings, and which one each output uses matters for
  correctness.** pglet stores the expression as written; 18.6 stores it after parse
  analysis. `deparse.rs` is one exhaustive match over two `RenderMode`s. `Portable` (the
  dump, the render probe) keeps `parse(render(e)) == e`. `Catalog` (`column_default`,
  `check_clause`, `pg_get_constraintdef`, `indexdef`) reconstructs 18.6's tree as a
  *rendering*, never by normalizing the plan. `docs/deparse.md`.
- **A constraint validates its own key list; the index it builds doesn't.**
  `PRIMARY KEY`/`UNIQUE` refuse a repeated key column (`42701`) and a foreign key's
  *referenced* list refuses one (`42830`). `CREATE INDEX`'s key list and a foreign key's
  *referencing* list accept repeats.

### Object names: `docs/names.md`

- **Names written back out are quoted by `lexer::quote_ident`, the `fmtId`-style renderer,
  and the caller deals with any over-quoting.** The SQL function `quote_ident` and
  `pg_get_serial_sequence`'s result are values, so they use 18.6's rule instead
  (`lexer::pg_quote`).
- **Constraint names live in two namespaces, and a generated name gets a suffix instead of
  being refused.** There's one name pool across all four constraint kinds (`42710`), plus
  the `pg_class` relation namespace for a PK/UNIQUE's index (`42P07`). A declared name
  that collides is the user's mistake; an auto-generated one gets a digit appended.
- **A constraint's name is generated once, at execute time, and is the same everywhere.**
  The parser only knows declared-or-nothing, the catalog always has a name,
  `ConstraintNames` is the only link between them, and the generated name is persisted.
  The order names are generated in, per route, is part of the contract.
- **Sequence names follow the same rule over a *different* namespace, because a sequence
  is a relation.** `Schema::relation_name_taken` treats tables, indexes and sequences as
  one pool.
- **The engine names an unnamed index the same way it names a sequence, and both are
  truncated to 63 bytes.** The constraint name generators share the truncation and the
  digit loop.
- **A table's name is also a type name, and each CREATE checks the same namespace 18.6
  checks.** `Schema::type_name_taken` holds the enums and each table's row type. A table
  or sequence with an enum's name (including a `SERIAL`'s generated one) is `42710`, after
  the relation check's `42P07`. An enum with a table's name is `42710`. An index doesn't
  check the type namespace.
- **A relation's column names are a set, and some names are already taken by the heap.** A
  repeated name and a system column's (`SYSTEM_COLUMN_NAMES`) are both `42701`, raised by
  the statements that add a column name (`CREATE TABLE`, `ADD COLUMN`, `RENAME COLUMN`). A
  new `Plan` variant that puts a column name into a relation makes that list stale.
- **A statement's target column list is a set.** A column can be assigned at most once per
  statement: `42701` for an `INSERT`'s or `COPY`'s column list, `42601` for an `UPDATE`'s
  or `ON CONFLICT DO UPDATE`'s `SET` list. Two functions check this, on two different
  keys: `claim_target_column` on the resolved position and `refuse_duplicate_assignments`
  on the folded name.

### Sequences and the dump: `docs/sequences.md`

- **A sequence's `start` is not its counter, and `owner` is a third fact.** The catalog
  `Sequence` record is `{last_value, start, owner}`. A counter update only changes
  `last_value`.
- **pglet must forbid any link Postgres can't represent, and code that reads the link must
  not assume it's forbidden.** Here the identity-column ↔ sequence tie is two ordinary
  facts that can each change. The DDL checks that keep them together and the resolver's
  narrow exemption are both needed; neither replaces the other.
- **Once a cross-object reference is persisted, any existing leak of the referenced object
  becomes a dump bug.** The invariant: **any database state built by statements pglet
  accepts, through any entry point whose state a dump reads, must dump to something that
  loads into stock Postgres and back into pglet**, catalog and rows. Where a faithful dump
  isn't possible, the export errors instead of writing SQL that restores incompletely with
  exit `0`.
- **Sequence counters aren't rolled back. The exception is about a replaced *cell*, not a
  kind of statement.** A statement that swaps the cell (`RESTART`, a `DROP` that drops the
  sequence, …) restores the value read before it ran (`Plan::swapped_sequences`).

### Indexes: `docs/indexes.md`

- **Index probes are exact or not used.** A probe value coerced to the indexed column's
  type is only used if it's exactly equivalent. Otherwise the planner skips the index and
  filters rows, so an inexact probe costs speed, never correctness. The foreign-key probe
  follows the same rule, except where 18.6 itself casts the child.
- **An index range read never returns a row whose key is NULL, whatever the index holds.**
  Its lower bound is never below the smallest key a non-NULL value has
  (`index_keying::encode_range_bounds`, which both backends and the in-transaction read
  use for their bounds). A read with no bounds returns every row only when no key is NULL.
  An ordered scan is planned when the column is *declared* `NOT NULL`, and every statement
  that sets that declaration on existing rows reads them. The identity clause, which reads
  none, is `55000` on a column not already declared `NOT NULL` (`EDGES.md` row 38 keeps
  its legacy store).
- **A simple `UPDATE` / `DELETE` uses the read path's equality probe only when nothing the
  probe skips evaluating can fail, and it writes the rows it finds in `RowId` order.**
  Ranges aren't used (a B+tree write runs in a storage transaction, where a range lookup
  reads the whole table). The rest of the `WHERE` must pass `dml_residual_is_certain`'s
  whitelist, an unbound parameter or one with no operator skips the probe at execution,
  and every candidate row is tested against the whole `WHERE`.
- **Index selection has to ask what an index *is*, not just what it covers.** Selection
  asks `executor::index_method_for` (the same derivation storage uses), so a GIN index is
  only offered for containment. It also checks the key column's **order**:
  `single_column_index_for` skips an enum key column, because the enum's order is member
  position while the key encoder encodes label bytes.
- **A float key is the `float8` it widens to, ordered like 18.6's `float8_cmp_internal`,
  and values that order calls equal share one key.**
- **A container value's key encodes the comparator's order as bytes.** `jsonb` and array
  keys are built so that `memcmp` of two keys equals `values_compare` of the two values,
  including `Equal`. One shape is refused (`0A000`): a non-unique B-tree on a single bare
  container column, because `index_method_for` derives GIN for that shape and the catalog
  records no method to say otherwise (`EDGES.md` row 25).
- **An `ON CONFLICT` inference list is a set, and matching an index means set equality.**
  It's containment both ways, so a subset is still refused with `42P10`.
- **An index entry is sized the way 18.6 sizes it, at every entry point, checked in 18.6's
  order.** There's one size (`executor::index_row`, 18.6's `index_form_tuple` layout) and
  18.6's three `54000` errors, checked in 18.6's order, for every entry a write, a
  foreign-key action or an index build adds (over the table's indexes in creation order),
  and for every entry storage maintenance adds. Residuals that error: `EDGES.md` rows 191
  and 192. Silent ones: rows 95 and 104. Order differences: rows 92, 43, 166 and 194.

### Statements, transactions and clocks: `docs/storage.md`

- **A transaction block is one state machine, and every host drives the same one.**
  `pglet`'s `TransactionSession` owns the aborted-block state, the savepoint stack,
  whether the block holds the writer, and the exit classifier. Hosts dispatch on the
  `TransactionCommand` it carries, never on the command tag.
- **When the device refuses a write, the statement is dropped if the host can take it
  back. Otherwise the store fails.** A dropped statement returns `53100`/`58030` and the
  database keeps working. Otherwise the statement returns the same code and every later
  one gets `57P02` until a reopen reads the durable slot.
- **Only one connection's block can stage writes at a time. It takes *the writer* at its
  first write and holds it until the block ends, re-basing every savepoint frame on what's
  committed at that moment.** A second writer waits (on the server, up to `lock_timeout`,
  then `55P03`) or is refused with `55P03` (in the embed); a `NOWAIT` or `SKIP LOCKED`
  read never waits for it.
- **The clock functions return one of two instants, fixed per statement and per open
  block. Only `clock_timestamp()` reads the clock on every call.** A host marks each
  statement's start (`builtins::start_statement`), and an open block stores its start in
  `SessionSettings`, so the thing that can go stale is the list of places that mark a
  statement. `docs/temporal.md` § The transaction and statement clocks.

### Hosts and the wire

- **A plan cached by `execute_bound` must give the same answer as parsing its text again
  (except for the native parser's `54001`), and `plan_cache`'s `Stamp` is what guarantees
  that.** Every input that parsing or parameter inference reads has to be either a stamp
  field (`Schema::generation`, the thread's depth limit and unknown-type policy, and
  natively its stack bounds) or something that clears the cache (`schema_mut`,
  `set_stack_budget`). An input that's neither means a cached plan can silently return
  wrong answers, and the differential fixtures won't catch it. `docs/param_binding.md`
  § The bound entry point's plan cache.
- **A client reading a structured error field gets what 18.6 sends, and a field pglet
  can't fill in truthfully is left out, not made up.** One builder (`Error::wire_fields`)
  feeds the native server's `ErrorResponse`, and the wasm error reads the same accessors
  it's built from. The differential harness counts a missing field as agreement, so unit,
  executor and host tests cover the rest. `docs/errors.md`.
- **A result set with zero columns is still a result set.** Whether a statement returns
  one is tracked as its own fact (`ResultShape`), never inferred from an empty column
  list. Two places produce that fact, `Plan::output_columns_scoped` and the executor's
  `QueryResult::shape` sites, and nothing checks they agree. `docs/declared_types.md`
  § Whether there is a descriptor at all comes first.

## Architecture

- **Sync core.** No async in `pglet` / `pglet_storage`; the server handles I/O.
- **Thread-per-connection** native server.
- **Storage trait** (defined in the `pglet_core` leaf crate) with swappable backends:
  in-memory (tests) and a Copy-on-Write B+tree (the default; in-memory unless `--data-dir`
  makes it persistent). See `docs/storage.md`.
- **MVCC via root versioning.** Autocommit SELECTs read a lock-free snapshot (atomic root
  pointer); writes take **the writer** (single-writer).
- **The socket is configured, not merely accepted, and the response path is buffered.**
  `set_nodelay(true)` on every accepted connection (a silently Nagle'd one serves every
  query ~70× slow, measured), and a `BufWriter` every waiting path must flush or the two
  ends deadlock. `docs/storage.md` § The socket and the response path.
- **The durable on-disk layout** is **single-file double-meta, no WAL**. Native and the
  `opfs` wasm build share **one** `DoubleMetaStore` core, differing only in the `BlockIo`
  shim (`FileBlockIo` native / `OpfsBlockIo` over OPFS); the default wasm build links no
  durable store. See `docs/storage.md` and `PLAN.md` §3.

### Crates

- `pglet_core` — the leaf crate (serde/time/thiserror only), which everything else depends
  down on: values and their codecs, errors, the `Storage` trait, the server-encoding scan
- `pglet_sql` — SQL front-end: lexer + native parser, planner, executor, catalog
- `pglet_storage` — the storage backends. Depends on `pglet_sql` (not the reverse) for
  stored-`Expr` eval — expression/partial-index maintenance + GIN decompose
- `pglet_wire` — the wire protocol, a pure codec: `&[u8]` ↔ message structs, no I/O. The
  server owns sockets and session state. Its one workspace dep is `pglet_core`, not the
  SQL front-end
- `pglet` — embed facade: `Database`, whose parse→bind→execute→persist driver the bench
  and `pglet_wasm` run. The native server opens one, takes it apart (`into_parts`) and
  runs its own driver (`pglet_server`'s `execute.rs`, and `publish_autocommit` in its
  `connection.rs`) over the facade's storage adapters and `TransactionSession`
- `pglet_server` — native TCP server, a library and a thin binary over it
- `pglet_wasm` — wasm-bindgen bindings: in-memory, and browser/OPFS behind the default-off
  `opfs` feature, which the npm package ships without
- `pglet_testing` — dev-dependency-only test toolbox; never reachable from a shipped
  artifact, which `cargo xtask check-release` (chained into `check`) enforces
- `pglet_tests` (the harness binaries), `pglet_bench`, `xtask` (the gate runner, the
  measurement set, the release audit)

Modules that are the single home for a rule, beside the ones the engine rules name:

- `pglet_sql`'s `executor/heap_row.rs` — 18.6's heap-row and value sizes: the write-time
  TOAST watch (`Storage::rows_untoasted`) and `pg_column_size`'s answers
- `pglet_sql`'s `catalog/constraints_view.rs` — the one constraint enumeration and
  renderer, feeding `pg_constraint`'s rows, `pg_get_constraintdef` and the dump's
  `ADD CONSTRAINT`
- `pglet_core`'s `file_lock` — the one flock, a default-off feature so the wasm build
  never compiles `std::fs`

### Type system

Types live in `pglet_core`'s `types` module; SQL-type mapping in
`executor/type_resolution.rs` matches each type explicitly.

- **Arrays and enums** — an array is one-dimensional, a `Value::Array` carrying its
  element type, with per-type array OIDs (`docs/arrays.md`); enums are text + a catalog
  member set, ordered by member position (`docs/enums.md`).
- **NUMERIC / DECIMAL** — an in-house base-10 bignum (`PgNumeric`, no external dep — the
  decided posture): exact comparison (never via `f64`). One `apply_typmod` serves the
  column form and a cast alike, and every write path storing a non-NULL value reaches it
  through one store finalizer (`coerce_column_value`). `docs/numeric.md`.
- **DATE / TIME / INTERVAL** — malformed input is `22007`, out-of-range `22008` — for
  DATE, TIME and INTERVAL; **the timestamp types answer `22P02` for malformed input** and
  18.6's `22008` / `22009` for a field out of range (`EDGES.md` row 96).
  `docs/temporal.md`.
- **The date domain is `0001-01-01` through `9999-12-31`** — `date`, `timestamp`, and
  `timestamptz` read in UTC; pglet models no BC. A finite value outside it is refused
  where it is produced, bound through `execute_bound` or stored, through
  `check_date_domain` / `check_timestamp_domain` (`pglet_core::types`); `infinity` and
  `-infinity` pass. A refusal is loud, mostly `22008` (`EDGES.md` rows 142 and 51 are its
  residuals). `docs/temporal.md` § The date and timestamp domain.
- **Sub-second precision** — `timestamp(p)`/`timestamptz(p)`/`time(p)`/`interval(p)` round
  half away from zero about the value's *internal* zero (µs since 2000-01-01, not the wall
  clock), through one `round_micros_to_precision` in `pglet_core`; `p > 6` clamps to 6,
  `p = 6` rounds nothing but is still recorded, so `timestamp(6)` isn't the same as a
  bare `timestamp`. `docs/temporal.md` § Sub-second precision.
- **`timestamptz` text encoding matters:** only the *column* OID carries the tz/no-tz bit,
  so the text encoder is column-type-aware, an array's elements included — a missing `+00`
  offset makes a text-protocol driver silently shift the instant.
- **`name` / `name[]` are declared types with no column form** — as are `oid` and `"char"`
  (`type_oid_to_sql_name`'s `None` arms) — and `name` is refused as a column type or a
  cast target. `docs/compatibility.md` § Session information functions.
- **Fail-loud gaps:** `TIMETZ` and any unrecognized type are `42704`, never a silent
  coerce — one type-name reader (`parser::parse_type_name`, whose scalar half the typed
  constant reads directly), one resolver (`executor`'s `resolve_type_name`, entered as
  `resolve_column_type` or `resolve_constant_type`). Legacy lenient coercion is the opt-in
  `--coerce-unknown-types` flag / `Database::set_coerce_unknown_types`.
- **Store versioning:** three kinds of change outside the storage crate break the format:
  a new, moved or removed field on anything reachable from `Schema`; a variant added
  anywhere but last to `Expr` or to another enum `Schema` reaches; and a change to what a
  stored expression evaluates to or to an index key's bytes, since a `CHECK` admitted rows
  and an index was built under the old answer. No test of the magic or the variant order
  sees the third. `crates/pglet_storage/src/btree/CLAUDE.md` § Page Layout. The bump
  ledger and the scheme: `docs/storage.md` § Store versioning.

## Commands

Tasks are `package.json` scripts, run as `npm run <name> -- <flags>`.

```bash
npm ci                            # the JS dependencies, before any JS task
cargo run -p pglet_server -- --storage memory   # MemoryStorage: no MVCC, no persistence;
                                                # a failed autocommit DML's partial effects
                                                # stand (EDGES.md row 40)
npm run server                    # dev server on :5433: rebuilt and restarted on a .rs change under crates/
npm run test                      # the suites package.json's "test" chains (auto-spawn servers) — not every test:*;
#                                   test:binary, test:integration:server, test:power-loss, test:soak are among those outside it
cargo test -p pglet --test integration fk_on_update::   # one file's tests. A file in crates/pglet/tests/ or
#                                   crates/pglet_sql/tests/ is a `mod` of its integration.rs unless Cargo.toml names it
#                                   as a target, so declare a new one there
cargo test --workspace            # Rust unit + integration tests (incl. crash fuzz); without `--features pglet_wasm/opfs`
#                                   it skips the persistent binding's host tests, which test:rust runs
npm run wasm:build:opfs           # the wasm build with the `opfs` feature on, into pkg-opfs/ — the one build exporting
#                                   PgletBtreePersistent (examples/browser's persistent page, test:browser's OPFS worker)
npm run matrix:artifacts          # build release server + wasm pkg, print the fuz_app db-matrix setup
npm run spy:start                 # wire-protocol logging proxy on loopback, :5434 → :5432
npm run publish:npm -- --bump patch   # release @fuzdev/pglet-wasm — USER-RUN, dry-run default
```

The TypeScript tools are a gro project under `src/`: `src/lib/` holds their code, each
taking what it reaches (dirs, programs, output) as deps; `src/tasks/*.task.ts` are the
composition roots, which root themselves on their own file's location (never the working
directory) and which `package.json` scripts run with `gro task`; `src/test/` holds their
vitest suites. Outside it are `tests-web/` (the integration suites), `benches/` (the
measurements, plain Node scripts but the size gate, which is `src/tasks/size.task.ts`) and
`scripts/` (the npm package's plain-Node legs).

**`measure:release` (`cargo xtask measure`) is the counterpart to `cargo xtask gates`** —
*what are the numbers* rather than *is the engine correct*, meaningful only on an idle box
with a live Postgres. Only its exit-proof step needs a fuz_app checkout
(`PGLET_FUZ_APP_DIR`, default `../fuz_app`). Every bench step overwrites a recorded
results JSON, so probe it with `--dry-run`. It ends by printing every figure the README,
the npm README and `TRADEOFFS.md` quote from a file its steps write; the multiples and
size ratios are computed by the benches, never divided by hand. The rest:
`crates/xtask/src/measure.rs`'s module doc.

Benches print by default; `--update` (or the `:update` task) refreshes the recorded JSON
(`benches/README.md`). Run them with `--release` (the tasks do).
`benches/lib/bench_stats.ts` and `crates/pglet_bench/src/stats.rs` reproduce
`@fuzdev/fuz_util`'s statistics — a change to one is a change to all three, or it is a
bug.

Ports: 5432 real Postgres (fixture generation), 5433 dev server, 5434–5499 for servers the
Rust harnesses spawn, a port the kernel picks for each `tests-web/` server suite's own
server (`--port 0`) and for the browser tests' static server, 8001 `wasm:serve` (loopback
only). Address the Postgres oracle and the pglet servers as `127.0.0.1`, not `localhost`.

## The gate runner

`cargo xtask gates` runs the gate set — each as `npm run <name>`: `check`, `size:check`,
`test:wasm`, `test:rust`, `test:fixtures`, `test:fixtures:profile-lock`, `test:dump`,
`test:pg-dump`, `test:copy`, `test:keywords`, `test:concurrent`, in that order — under an
exclusive lock, writing a log per task under `target/gates/`. Carry two things when
reading a run: interleaved runs fail in ways that look exactly like a real regression, and
**a killed run's log reads green right up to the kill** — read the summary's `KILLED` /
`FAIL(n)`. `--check` fails a run against `tests/gates_baseline.txt` (its header says on
what — a skipped gate included), and `--update` refuses a run with failures. It is not in
`npm run check`, which stays hermetic. The why: `crates/xtask/src/gates.rs` and
`runner.rs`'s module docs; prerequisites: `CONTRIBUTING.md` § Running the checks.

`npm run check:docs` (rustdoc under `-D warnings` over every feature, chained into
`check`) fails a `` [`Name`] `` in a doc comment that resolves to no item, an invalid HTML
tag, a bare URL, and an explicit link target the label already resolves to; it cannot see
whether the sentence around a link is true. It is not the only gate that reads doc
comments: `check`'s clippy fails some prose structure too (`doc_lazy_continuation`,
measured). A reference the link syntax cannot express — a `#[cfg(test)]` test name, a
feature-gated module — takes backticks instead.

## The oracle override

The harnesses reach the Postgres oracle through `pglet_tests`' `POSTGRES_CONFIG`, derived
once per process from **`PGLET_PG_URL`** (a libpq URL or a `key=value` conninfo; unset,
`host=127.0.0.1 port=5432 user=postgres dbname=postgres`; malformed, a loud refusal naming
the variable, never a fallback). **The harnesses reset the `public` schema of whatever it
names.** `cargo xtask measure` reaches `127.0.0.1:5432` from its own constant instead.
What else doesn't read the variable, and what the CI job does, is
`crates/pglet_tests/README.md` § Environment. Session identity, passwords and the warning
for contributors are `CONTRIBUTING.md`.

## Build profiles

Two build shapes over one core, selected by the default-on `index_acceleration` Cargo
feature: **default** (acceleration ON) and **stripped** (`--no-default-features`: the
planner emits `Filter(Scan)` for every predicate, so an index is *intended* to change only
speed, never a result). `EDGES.md`'s header names the exceptions we've measured; there may
be others. The strip is a **size-floor lever, not a fixture-speed one**, so the
test-fixture audience keeps acceleration ON. Run the full stripped pass
(`PGLET_NO_INDEX_ACCEL=1 npm run test:fixtures`) by hand when a change touches index
selection, the `IndexScan` / `IndexRangeScan` / `GinScan` read paths, or a gate one
profile reaches and the other cannot; what a green `@profile-lock` run does and does not
prove is `docs/indexes.md` § Build profiles.

## SQL fixtures

Fixtures in `tests/fixtures/` compare pglet output against real Postgres:

```sql
-- @setup
CREATE TABLE users (id INT, name TEXT);
-- @test
SELECT * FROM users;
```

`tests/README.md` § Directives is the contract for writing one — the directives, their
grammar, the required justifications and the known limits. To carry: **an unknown
directive is a hard parse error**, not inert comment text; an `@expect-error:<label>`
fixture must match Postgres's SQLSTATE wherever Postgres also errors (where Postgres
accepts, any error passes); and the `@test`'s last statement's rows are compared in both
wire formats unless `@text`/`@param` narrows it to one, with each column's declared type
OID compared on both legs (`docs/declared_types.md`). `npm run test:fixtures:update`
regenerates expected output from the Postgres on :5432.

**Conformance reference — keep a PostgreSQL source checkout at `../postgres` and consult
it when implementing** (docs under `doc/src/sgml/`, plus the C for exact behavior). Before
writing code for a SQL feature or fixing a divergence, read the relevant source/docs for
the exact semantics — result type, scale, NULL handling, SQLSTATE, edge cases — rather
than guessing or web-searching (workspace policy), then lock it with a differential
fixture: the running :5432 instance is the ground truth for the harness, `../postgres` for
*why*. A checkout of the development branch (its `configure.ac` names the version) runs
ahead of the 18.x oracle, so a catalog entry there may not exist on :5432; when they
split, the **running instance wins** — it is what the fixtures assert — and the rule's own
comment names the divergence.

## Conventions

- `unsafe` is forbidden by `[workspace.lints.rust] unsafe_code = "forbid"`. `pglet_wasm`
  alone re-pastes the lint set with it at `deny`, which `opfs_block_io.rs` alone lifts
  (`#![allow(unsafe_code)]`, compiled only under the `opfs` feature) for the OPFS sync
  handle's `unsafe impl Send`/`Sync`, justified by single-threaded WASM — keep it audited
  and rare.
- Every dep is weighed against the size budget (`TRADEOFFS.md`).

### fuz-stack conformance

pglet takes the fuz-stack conventions and not sibling crates: no manifest has a path
dependency outside the repo, so a lone clone, anywhere on disk, builds, checks and runs
its gate set with no sibling checkout present (the gate set's own prerequisites are
`CONTRIBUTING.md` § Running the checks).

`rust-version` is kept at the minor of the toolchain `rust-toolchain.toml` pins, and the
wasm size baseline is that toolchain's output, so moving it moves the size gate.
