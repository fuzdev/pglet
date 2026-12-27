# pglet plan

Roadmap and status. pglet is a small Postgres-compatible-ish engine; see
`README.md` for the pitch and `CLAUDE.md` for architecture. The long-term aim is
**full PostgreSQL conformance, delivered as optional compile-time layers** — a
build carries only what its consumer needs, and pglet is never positioned as a
replacement for upstream PostgreSQL (it serves the places a real server doesn't
fit: test suites, browsers, embedded/local-first apps).

Where it stands: size and startup are measured and met (§ 1), the durability and
constraint mechanisms are built (§§ 3 and 4), the SQL fuz_app's auth, fact and cell
layers issue runs end-to-end (§ 5), and the generic-conformance bar, which is the
**test-fixture release** gate, is met (§ 7). What keeps the engine from real data is
accrued soak time and the open residuals in `EDGES.md` (§ Maturity).

## Status

**Do not store data you can't lose yet — for maturity reasons** (§ Maturity).

What works, and with what caveats, is [`docs/compatibility.md`](docs/compatibility.md): a
table of the features it tracks, each with its status, over each feature's full record.
The recorded divergences are [`EDGES.md`](EDGES.md)'s rows, and a reference of the form
"row 47" indexes that file. Two standing ceilings neither has a row for: results are **fully
materialized** (no streaming scans — the memory cliff at real-data scale), and there is
**no `EXPLAIN` and no cost-based planner** (rule-based index selection, nested-loop
joins, no stats). What is excluded for cause rather than unbuilt — a general regex engine (`~` /
`!~` answer an anchored literal prefix only), the jsonpath `@?`/`@@` language,
multi-dimensional arrays — is § 7.

Green is defined by the locked gate set: `cargo xtask gates --check` against
`tests/gates_baseline.txt`, which is also where the fixture, test and declared-type
counts live.

## Roadmap

### 1. Size and startup — benchmarking + size lock-in

Size and startup are **measured and meet their targets**. The headline figures are
`README.md` (intro and § Size and startup) and `TRADEOFFS.md` (size, release
profile, startup, the `index_acceleration` size-floor lever); the recorded numbers are
`benches/*_results.json`, `benches/size_baseline.json` and
`benches/pglite_size_comparison.json`, and what each bench may and may not be read as is
`benches/README.md`. Of these, only size is gated. The harness takes no criterion and no
new Cargo dependency, and `cargo-bloat` does not support the wasm target.

**Open in this track:** a B-tree index-accelerated lookup leg **vs SQLite** plus join and
transaction read shapes (`bench:gin` and `bench:index-accel` measure only the
pglet-vs-pglet ratio today), and an **OPFS-persistence perf leg** inside the existing
browser harness (`tests-web/browser/run.ts`). The bar those close against: beat pglite
decisively on startup and size, stay within an acceptable factor of SQLite on throughput
with no dubious shortcuts, and weigh every perf win against gzipped size.

### 2. fuz-stack Rust conformance + approved deps

In place: `CLAUDE.md` § fuz-stack conformance and § Conventions, `TRADEOFFS.md` § Dependency
footprint, and `CONTRIBUTING.md` § Running the checks.

### 3. Durability correctness

**Layout: settled — single-file double-meta, no WAL.** Two meta slots; a commit writes
the batch's CoW pages, fsyncs, writes the alternate slot and fsyncs again (the second
fsync is the commit point); recovery picks the higher-txid valid slot — CRC-valid, with page ids
the store can hold — and falls back on a torn write. Crash-safety is the **native** target; browser/OPFS is **best-effort**. Both
targets run one `DoubleMetaStore` core, differing only in their `BlockIo` shim — the
mechanism, the store versioning and the known bottlenecks are `docs/storage.md` and
`crates/pglet_storage/src/btree/CLAUDE.md`.

**A WAL is rejected for batched commits**, whose measured cost is nearly all CPU and almost no
fsync: a write-ahead log moves fsync and IO placement only, so it could not make them
faster and would add size.

**Tested, not proven**: each instrument checks the workloads it runs. They are
fault-injection crash tests, power-loss images of recorded workloads, a real-process
`kill -9` + soak suite, a corruption sweep with a coverage-guided fuzz target, and a
root-gated `dm-flakey` harness for true power loss, which a `kill -9` cannot simulate (it
cannot lose fsynced-but-cached data the way pulled power can). All pass; the last needs root,
so it is opt-in (`npm run test:power-loss`). What each covers is `docs/storage.md` § Open limits and the
durability instruments.

**A write the device refuses** is dropped with its statement where the host can take the
statement back (`53100`/`58030`, serving on), and otherwise answers the same code and fails
the store: every later statement is `57P02` until a reopen reads the durable slot — the
native server reopens for its next connection (`docs/storage.md` § Crash Recovery).

**Large values are stored out of line**, in a chain of overflow pages, so a row is not
bounded by a page (`crates/pglet_storage/src/btree/CLAUDE.md` § Page Layout). **Index
entries are sized as 18.6 sizes them** and refused `54000` at its limits
(`docs/indexes.md` § An index entry is sized as 18.6 sizes it, with the residuals).

Open rows around the store include a recovered free list trusted not to hold live ids
(`EDGES.md` row 207), a reopen that holds an open block's DDL (211), a drawn sequence value
re-issued after a reopen (214), and a block's staged rows carried across
`Database::into_parts` (216).

### 4. Constraint enforcement

Enforced on every write path: NOT NULL, CHECK, every unique index (single-column,
composite, partial, `NULLS NOT DISTINCT`, expression-keyed), and foreign keys — single and
composite, with every `ON DELETE` / `ON UPDATE` action. No
`DEFERRABLE`: every constraint is checked immediately, Postgres's non-deferrable default.
The action model, its measured limitations and per-feature caveats are
`docs/compatibility.md`'s *NOT NULL / CHECK constraints* and *PK / UNIQUE / FK constraints*
records and the `EDGES.md` rows they cite.

### 5. Spine-compat SQL features

The *spine* is the SQL fuz_app's auth, fact and cell layers issue. All of it runs
end-to-end on both pglet legs (native server + in-process wasm), validated byte-for-byte by
the differential fixtures, and so do the non-spine column types (DATE, TIME, INTERVAL,
NUMERIC). Per-feature status: `docs/compatibility.md`. The design principle beneath it —
parameters and correlated columns resolve at eval time against an `EvalEnv`, so a prepared
statement holds one immutable plan and nothing rewrites it per binding — is `docs/scope.md`.

### 6. Introspection depth

Grow `pg_catalog` / `information_schema` (and the catalog functions) only as the
spine and tooling actually need them — captured, not guessed. What is synthesized so far,
and the columns not modelled, are `docs/compatibility.md`'s *pg_catalog introspection* and
*information_schema* records.

Three rules govern what these views answer:

- **A constraint's name is read from the catalog, never re-derived.** A PK/UNIQUE reports its
  index's name, which *is* the constraint's, and a CHECK the name the executor minted at DDL
  time, the same stored fact the violation message and the dump read. Handing a client a
  plausible but fabricated name, or omitting a constraint it has, is a failure the client
  cannot detect.
- **`NOT NULL` is `contype = 'n'`, a kind of its own**, as in 18.6's `pg_constraint`. Only
  `information_schema.table_constraints` and `check_constraints` relabel it CHECK. pglet
  keeps a column flag and synthesizes the rows from it in all three views.
- **`pg_constraint` and `pg_index` bind exhaustively**, so an unmodelled column is `42703`
  here where 18.6 answers it: a deliberate over-refusal over a fabricated column.

### 7. Generic-conformance bar

The bar for the test-fixture release: a first user pointing an existing Postgres suite at
pglet stops hitting *common* walls whose fix involves **no design decision and no size
cost**. Every such gap is implemented **to the Postgres spec** (the PostgreSQL source is
the oracle for *why*), with differential-fixture coverage (plus unit tests where the
harness cannot reach), on **forward-looking seams** — a real set-op plan node, one shared
typmod-capture path, never a point patch. **Met**, and locked by
`tests/gates_baseline.txt`.

**Deferred, loud, not silent:** a fractional numeric exponent and numeric `Infinity`. One
**silent** typmod residual stays: `char(n)` is length-enforced, not `bpchar`-blank-padded
(`EDGES.md` row 95 — the padding, the trailing-blank-insensitive comparator and the
index-key encoder must agree, and a real `TypeOid::Bpchar` is a store-magic bump).

**Excluded from the bar, each for cause:** a general regex engine and the jsonpath `@?`/`@@`
language (size), and multi-dimensional arrays (uncommon, and a foundational value-shape
change) — each fail-loud rather than silently approximated. `~` and `!~` answer one pattern
shape, `^` followed by literal characters (the prefix test a migrator's `nspname !~ '^pg_'`
needs), and refuse every other pattern `0A000` (`EDGES.md` row 251); `~*`, `!~*`,
`SIMILAR TO` and the `regexp_*` functions stay unimplemented.

## Non-goals

**Runtime** extensions/plugins, replication, and roles/RLS are hard non-goals.
Regex operators, ICU collation, and the timezone database are cut on size grounds.
Heavier SQL surface (general PL/pgSQL, stored procedures, triggers, full-text search)
is out of the **minimal** build today — the one exception is a *minimal* `DO $$ … $$`
block (the idempotent-`CREATE TYPE` idiom, `docs/compatibility.md`'s `DO` row), whose `EXCEPTION` handler is a
real subtransaction (transaction control inside the body is refused), deliberately
scoped so the floor doesn't pay for a PL/pgSQL interpreter. The modular direction is to make heavier
features opt-in compile-time layers rather than permanent non-goals — see
`TRADEOFFS.md` (Modularity, and the size reasoning).

Beyond these deliberate cuts, a range of Postgres **types absent by omission** —
composite/row, range/multirange, domain, geometric, network, bit-string
(`B'…'` / `X'…'`), XML, `money`, `pg_lsn`, `txid_snapshot`, `citext`, `json`, and the
`reg*` spellings other than `regclass` (`docs/compatibility.md`'s *pg_catalog
introspection* record) — are unimplemented and **fail loud** (`42704`, correct-or-loud) rather than silently
coercing. These are gaps rather than decided non-goals; they land on demand.
`42704` is the code for *using* such a type; a `CREATE`/`DROP` statement naming an
object kind the parser's dispatch does not carry — `CREATE DOMAIN` among them — answers `0A000` instead, per `docs/compatibility.md`'s row for them
and `EDGES.md` row 99.

`oid` and `regclass` are held out of that list. `oid` is a **declaration** type with no
column form: `CREATE TABLE t (a oid)` and `SELECT 1::oid` are `42704`, while
`pg_constraint.conrelid` is declared `oid` as on 18.6. A `::regclass` cast answers the
relation's **name** as `text`, where a `regclass` *column*, and a cast to `regclass[]` or
`regclass(n)`, are `42704` (`EDGES.md` rows 85 and 118).

## Maturity

Single-author prototype, actively developed, with a strong differential-testing
methodology and real crash testing (§ 3). A large-dataset soak harness
(`npm run test:soak`) drives sustained mixed churn with periodic `kill -9`/recover over a
rich multi-table schema and audits the reopened store, and every invariant holds through 1M
rows. What is left is accrued soak time at larger tiers, on a young hand-rolled engine;
browser/OPFS persistence is best-effort (crash-safety targets the **native** build). Treat as a
research-grade embedded engine, not a store of record — yet.
