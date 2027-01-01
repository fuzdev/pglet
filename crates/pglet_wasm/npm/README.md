# @fuzdev/pglet-wasm

> fast and small embeddable postgres for speeding up your tests

[pglet](https://github.com/fuzdev/pglet) — a small Postgres-compatible-ish embedded engine
in Rust — as an in-process WebAssembly database with a `pg`/PGlite-shaped adapter. Small
(~679 KB gzip) and fast to start, it's built for **test fixtures**: spin
up a real Postgres-dialect DB per test, seed it, `fork()` it, throw it away. Measured on a real
production app's test suite: **~6.1× faster than pglite** on the suite's engine work,
at **~1/7.8 the gzipped size** (~679 KB vs pglite 0.5.8's ~5.2 MB wasm + data).

> Early-maturity: great for tests and scratch DBs, **not yet a store of record**. pglet's
> internals are largely LLM-generated from PostgreSQL's documented behavior, held to a
> differential harness that compares every feature against a live PostgreSQL — the
> [project README](https://github.com/fuzdev/pglet) has the full background and
> status, and whatever isn't implemented aims to fail loud rather than approximate.

## Install

```
npm i @fuzdev/pglet-wasm
```

Node 22 or later (`engines`), or a browser through a bundler.

## Use

```js
import {create_pglet_db} from '@fuzdev/pglet-wasm';

const db = create_pglet_db();
await db.query('CREATE TABLE users (id BIGINT PRIMARY KEY, name TEXT, tags TEXT[])');
await db.query('INSERT INTO users VALUES ($1, $2, $3)', [1, 'ada', ['a', 'b']]);

const {rows} = await db.query('SELECT * FROM users WHERE id = $1', [1]);
// rows[0] = { id: 1n, name: 'ada', tags: ['a', 'b'] }

await db.transaction(async (tx) => {
	await tx.query('UPDATE users SET name = $1 WHERE id = $2', ['ada lovelace', 1]);
});

const forked = await db.fork(); // cheap CoW branch of the committed state — the per-test primitive
await db.close();
```

On the **browser** (a bundler picks the `default` entry) initialize the wasm first; on
**Node** it auto-initializes at import, so `create_pglet_db()` just works:

```js
import {init, create_pglet_db} from '@fuzdev/pglet-wasm';
await init();
const db = create_pglet_db();
```

`init()` fetches `pglet_wasm_bg.wasm` from beside the entry (`new URL(…, import.meta.url)`).
Vite and webpack 5 emit that file with the bundle; esbuild does not — copy
`pglet_wasm_bg.wasm` next to the bundle, or pass its URL as `init({wasm})`.

## Test fixtures — fork per test

**`fork()`** is a cheap copy-on-write branch of the committed
state, so migrate/seed a base **once** and hand each test an isolated copy — no re-running
schema SQL, no cross-test leakage.

```js
import {create_pglet_db} from '@fuzdev/pglet-wasm';

// once, in setup
const base = create_pglet_db();
await base.query('CREATE TABLE users (id BIGINT PRIMARY KEY, name TEXT)');
await base.query(`INSERT INTO users VALUES (1, 'seed')`);

// per test
const db = await base.fork(); // sees the seed; writes are isolated from base and siblings
await db.query(`INSERT INTO users VALUES (2, 'test')`);
// ... assertions ...
await db.close(); // base is untouched, still forkable
```

A fork can be forked, and forks are independent; `close()`ing one never disturbs the base.
`fork()` runs on the instance's lane after every statement issued before it, awaited or not, so it carries them.
Called from inside a running `transaction()` callback it rejects `25001` instead (see *Behavior*).

`fork()` branches **committed** state, so it rejects `25001` while a block is open on the
instance — commit or roll back the seed first. Serving it instead would hand the fork the
block's catalog writes over a heap without its rows: a pending `DROP TABLE` would hide a
committed table, a pending `ADD COLUMN` would widen the descriptor past the rows, and a
whole suite of fixtures would come out well-formed and empty.

## Value coercion

The wasm boundary hands JS the natural shapes; the adapter applies **one tested policy**,
recursing into array elements. A query that carries `pg` type parsers takes those instead
([`pg` type parsers](#pg-type-parsers)):

| pglet type | JS value | note |
|---|---|---|
| bool | `boolean` | |
| int2 / int4 | `number` | |
| **int8** | **`bigint`** | configurable — `{coercion: {int8: 'number' \| 'string'}}`; default `bigint` (no precision loss, and the value the engine hands over with no conversion) |
| float4 / float8 | `number` | a float4 is the number its text reads as (`1.1`, not the widened `1.100000023841858`), as node-postgres reads it; the text is Postgres's at the default `extra_float_digits` |
| numeric | `string` | its text, so no digit is lost, as node-postgres hands it over. `avg()` of an integer and `sum()` of a `bigint` are `numeric` too (`'1.5000000000000000'`), [with exceptions](#avg-of-an-integer-and-sum-of-a-bigint) |
| text / varchar / uuid / enum | `string` | |
| bytea | `Buffer` / `Uint8Array` | `Buffer` when available |
| timestamp / timestamptz | `Date` | parsed as UTC (pglet ≡ Postgres at `TimeZone=UTC`); `infinity` / `-infinity` are the numbers `Infinity` / `-Infinity`, as node-postgres answers them |
| **date** | **ISO `string`** | configurable — `{coercion: {date: 'date'}}` for a local-midnight `Date`, under which `infinity` / `-infinity` are `Infinity` / `-Infinity` |
| time / interval | `string` | Postgres's text (`'12:34:56'`, `'1 day 02:00:00'`); node-postgres parses an interval into an object |
| jsonb | parsed value | |
| arrays | element-wise | the same policy applied to each element |

### Params

Params follow the same policy in reverse. Pass:

- a `bigint` for an int8 column, so a value read back as a `bigint` round-trips
- a `Date` for a timestamp, sent as UTC
- a `'YYYY-MM-DD'` string for a `date` column
- an array of any of these for an array column

A string that holds a NUL character (`'\0'`) is refused with `22021`, since Postgres text cannot
hold one.

**Byte views.** A `Buffer`, a `Uint8Array` or any other typed array, or a `DataView` is bound as the
bytes its `byteOffset` and `byteLength` select, as `pg` sends it. What those bytes become depends on
the parameter's type:

| Parameter | A byte view is |
|---|---|
| `bytea` | stored as its bytes |
| `text`, `varchar`, `char(n)`, an enum, or no type of its own (`SELECT $1`) | read as text; `22021` if it isn't UTF-8 |
| any other scalar type | refused (`22023`) |
| an element of a `bytea[]` | stored as its bytes |
| an element of any other array | `\x` and its bytes in hex |
| the whole of an array parameter | an error with no code |

**A `bytea` parameter** also takes:

- a string, read as PostgreSQL reads one: `'\x6162'`, or the escape format
- a number or a boolean, stored as the bytes of its text
- a JS array, stored as the bytes of the array literal described below

Any other object is refused (`22023`): see
[Known differences](#known-differences-from-postgresql).

**A `text` or `varchar` parameter** takes any value, and reads it as the text `pg` sends for it:

- A JS array is an array literal with each string, number and boolean element quoted
  (`[1, 2]` → `{"1","2"}`).
- An object is its JSON.
- A number is `String(n)`. The exception is a whole number between 2^53 and 2^63 in magnitude, which
  is written with all its digits: `2**60` is `1152921504606846976` here and `1152921504606847000`
  through `pg`.

A `Date` and an object with a `toPostgres` method differ from `pg` too: see
[Known differences](#known-differences-from-postgresql).

### `pg` type parsers

A query can carry `pg`'s `types` hook, either as `query({text, types}, values)` (the `QueryConfig`
shape) or as `types` in the string form's options. That query then follows `pg` 8.16.3's contract
instead of the coercion table above:

- `types.getTypeParser(dataTypeID, 'text')` is called once per result field.
- Each non-NULL cell's **text form**, the text a Postgres text-protocol client receives, goes through
  the parser it returned.
- A NULL stays `null`, and the parser isn't called.

The text is Postgres's, with these known exceptions:

- A `char(n)` is unpadded.
- An enum column is declared `text` (OID 25), not its own type.
- A `float4` or `float8` can differ under `SET extra_float_digits` below `1`.

Dates, timestamps and intervals are ISO, UTC and `postgres`-style text. A `SET DateStyle`,
`IntervalStyle` or `TimeZone` to anything else is refused (`0A000`).

## API

- `create_pglet_db(options?)` → `PgletDb` — `options.coercion` sets the two knobs above
- `PgletDb.query<T>(sql, params?, {rowMode?, types?})` → `Promise<{rows, rowCount, oid, fields, command}>` (`rowMode: 'array'` → positional rows, a repeated column name's every value kept; object rows keep its last, as `pg`'s do; `types` → `pg` type parsers); also `query(config, values?)` with a `pg` `QueryConfig` (`text`, `values`, `rowMode`, `types`; `name` ignored)
- `PgletDb.transaction(fn)` — BEGIN/COMMIT, ROLLBACK on throw; `fn` gets a `tx` handle whose `query` runs inside the transaction; an outside `query()` serializes behind it (see Behavior)
- `PgletDb.fork()` → `Promise<PgletDb>` — cheap CoW branch of the committed state
- `PgletDb.close()` → `Promise<void>` — runs what is queued, then frees the wasm instance; the object also carries `[Symbol.asyncDispose]` (the same function) where the runtime has the symbol — undeclared in the types, so `await using` type-checks only with your own declaration
- `init(options?)` → `Promise<void>` — initialize the wasm outside Node (Node initializes at import, and `init` is a no-op there); `options.wasm` is a URL, `Response`, bytes or a compiled module to load instead of the file next to the entry. Calls made while a load is in flight share it (the first call's `wasm` decides), a call once it is ready resolves at once, and a call after a failed load starts a new one
- `init_sync({wasm})` — the synchronous form, from bytes or a compiled module; refused while an `init()` is loading
- `PgletDatabaseError` (type) — the shape a failed statement rejects with: `code` (the SQLSTATE), `severity`, and, where known, `detail`, `hint`, `position`, `schema`, `table`, `column`, `constraint` — `pg`'s field names

Every method runs on the instance's one lane, in call order.

## ORMs

**kysely** — a ready `Dialect` ships as a subpath (`kysely` is an optional peer dep):

```js
import {Kysely} from 'kysely';
import {create_pglet_db} from '@fuzdev/pglet-wasm';
import {PgletDialect} from '@fuzdev/pglet-wasm/kysely';

const db = new Kysely({dialect: new PgletDialect({db: create_pglet_db()})});
```

int8 columns come back as `bigint` (the default above), where kysely's Postgres typings and
kysely-codegen expect `string`; pass `create_pglet_db({coercion: {int8: 'string'}})` to match them.
A transaction's isolation level reaches the engine as it reaches Postgres, and an access mode
pglet does not model (`READ ONLY`) is refused (`0A000`). Savepoints through kysely's API are not
implemented yet.

The package's tests drive kysely's CRUD queries, its transactions and its `Migrator` through the dialect —
migrating to the latest, a rerun that does nothing, a failing migration rolled back whole, and `migrateDown`.
The `Migrator` locks with kysely's stock `PostgresAdapter` calls — `pg_advisory_lock` over a
`set_config('lock_timeout', …)` CTE, then `pg_advisory_unlock` — which on one in-process connection are always granted.

**drizzle** — its `node-postgres` driver wraps a `PgletDb` directly, no pglet-side code:

```js
import {drizzle} from 'drizzle-orm/node-postgres';
import {create_pglet_db} from '@fuzdev/pglet-wasm';

const db = drizzle(create_pglet_db());
```

The driver calls `query` with `pg`'s `QueryConfig` (`{name, text, rowMode, types}`), and `PgletDb.query`
honors its `types` as `pg` does (see *`pg` type parsers* above), so drizzle reads each column as it reads it over
node-postgres. Measured against drizzle over node-postgres on PostgreSQL 18.6 (its session at `TimeZone = 'UTC'`,
which is pglet's), over the `pg-core` column types and modes below — the integers, serials, `bigint` in
both modes, `real`, `double precision`, `numeric` in its three modes, `boolean`, `text`, `varchar`, `uuid`, `jsonb`,
`date`, `time`, `timestamp` in its date and string modes with and without a time zone, `interval`, an enum, and
arrays of all but the enum — every value, type and instant is identical in a process running in UTC and in one that is not; the
two that differ are listed after.
The package's tests drive CRUD, a committed and a rolled-back transaction, and a bound parameter of each coerced
type (`bigint`, `Date`, a `'YYYY-MM-DD'` string, a boolean, `text[]`, `bigint[]`, `Date[]`, a JSON value).

What still differs:

- **`char(n)`** reads back unpadded (`'ab'` where Postgres answers `'ab  '`): pglet stores `char(n)` as `varchar`.
- **`date({mode: 'date'})`** sends its `Date` as an ISO timestamp (`'…T00:00:00.000Z'`), which pglet's `date` input
  refuses (`22007`) where Postgres reads it — keep `date` columns in the default string mode.
- **Its migrator** starts with `CREATE SCHEMA IF NOT EXISTS "drizzle"`, and pglet has only the `public` schema, so
  `migrate(db, {migrationsFolder})` fails at that first statement (`0A000`). Pass `migrationsSchema: 'public'`:
  `migrate(db, {migrationsFolder, migrationsSchema: 'public'})` migrates, and a rerun applies nothing.

## Behavior

Every method returns a Promise, to match `pg` and PGlite, though the engine is synchronous and does
no I/O.

### Result shape

A result is `{rows, rowCount, oid, fields, command}`. `command`, `rowCount` and `oid` come from the
statement's command tag, by node-postgres's own rule. Each is `null` for a different set of
statements, so check them one at a time:

- **`command`** is the tag's **first word**: `CREATE TABLE` gives `CREATE`, and `ALTER SEQUENCE` gives
  `ALTER`. It is never `null` for a statement this adapter accepts.
- **`rowCount`** is the number of rows the statement **affected**. An `INSERT`, `UPDATE` or `DELETE`
  without `RETURNING` reports its count beside an empty `rows`. It is **`null`**, not `0`, for a
  statement whose tag has no count (`CREATE TABLE`, `BEGIN`, `DO`). `0` means the statement matched
  nothing.
- **`oid`** is the middle number of `INSERT <oid> <rows>`, which is `0` on any modern table. It is
  `null` for every other command.

**`fields`** has one entry per output column, and is `[]` when there are none. Each has the keys of
`pg`'s `FieldDef`: `name`, `tableID`, `columnID`, `dataTypeID`, `dataTypeSize`, `dataTypeModifier` and
`format`. The values are what `pg` reads off Postgres for the same column, with these differences
(`index.d.ts` has the rest):

- The table OID is pglet's own.
- A computed column's `dataTypeModifier` is `-1`, where Postgres sends a cast's modifier
  (`1.5::numeric(4,1)` is `262149` there).
- An enum column is declared `text`.

`format` is always `'text'`.

### Transactions

`transaction(fn)` runs `fn` between `BEGIN` and `COMMIT`, or `ROLLBACK` if it throws, and resolves to
what `fn` returns. Use the `tx` handle `fn` receives for work that belongs to the transaction. Once
the transaction settles, the handle's `query` rejects rather than run outside any transaction.

**An outside `query()` waits.** While a `transaction()` is open, a plain `db.query()` queues and runs
after the transaction ends, so an audit or telemetry write survives a rollback. PGlite's per-instance
mutex does the same, and a `pg` pool gives the outside statement its own connection.

- **Don't await an outside `db.query()` inside the callback.** It waits for the transaction, which
  waits for it: a deadlock, as on PGlite.
- **Call it without awaiting it** instead. If that query fails, the host still reports it as an
  `unhandledRejection` (`unhandledrejection` in a browser).

### What the deadlock looks like

pglet prints no warning, because no timer can tell a deadlocked transaction from a slow one that has an
un-awaited write queued behind it. What you see depends on the program:

- **`main()` called at the bottom of a module**, with no top-level `await` and nothing else keeping the
  process alive: it **exits 0 with no output at all**, on Node and Bun. It does not hang. Every
  statement after the deadlock goes unrun, and the shell reads success.
- **A top-level `await`**: Node warns *"Detected unsettled top-level await"* and exits 13. Bun hangs
  silently.
- **An open server or poller**: the process hangs with no output (measured on Node).
- **A test runner**: `node --test` cancels the test at its timeout.

pglet can't detect two more deadlocks, and they have the same symptoms:

- A callback awaits work that runs `db.transaction()` on the same instance, where that work was set up
  outside the callback: a job queue, a shared in-flight promise, a listener registered earlier, or a
  request to your own server. It waits forever, as on PGlite.
- Across two instances, A's callback awaits `B.transaction()` while B's callback awaits
  `A.transaction()`. This is the lock-order deadlock of any two locks.

### Concurrent and nested `transaction()` calls

**Concurrent calls queue.** A `db.transaction()` made while another one's callback is running waits,
then runs as its own block after the first commits or rolls back, as on PGlite or a `pg` pool. So
concurrent request handlers that each run a transaction all succeed, in call order.

**A nested call is refused.** A `db.transaction()` made from **inside** a running callback, including
through awaits, timers and helpers the callback calls, would wait for the transaction it is part of.
Use the `tx` handle instead, with `tx.query('SAVEPOINT …')` for a nested level, or a separate instance
forked beforehand.

**In a browser, any `db.transaction()` call made while a callback runs is refused**, nested or not. Telling the two apart
takes `AsyncLocalStorage`, which the Node entry has and a browser doesn't, and a nested call that queued
would hang silently. A call made before the callback began still queues; in practice that means the same
synchronous turn. Start concurrent transactions up front there, or `fork()` an instance for each.

Node and Bun both resolve the Node entry, through the `node` export condition. A bundle resolved without
that condition (esbuild `--platform=browser` or `neutral`, a Workers target) gets the browser entry's
behavior, even where `AsyncLocalStorage` exists.

### Transactions you open with `query('BEGIN')`

kysely and drizzle open transactions this way. Three rules differ from `transaction()`:

- **One block at a time.** An instance is one connection, so a `query('BEGIN')` while a block is open
  fails with `25001` rather than join the open block. For concurrent transactions, `fork()` an instance
  for each.
- **An outside query joins the block.** pglet can't tell it from the block's own statements, so an
  outside write made between the `BEGIN` and its `ROLLBACK` is lost with the block. PGlite and a single
  `pg.Client` do the same, and a `pg` **pool** keeps the write by running it on a second connection. Use
  `transaction()` where an outside write must survive, or write to an instance forked beforehand.
- **`transaction()` inside the block is a savepoint.** It runs `SAVEPOINT` / `RELEASE` / `ROLLBACK TO`
  rather than `BEGIN` / `COMMIT` / `ROLLBACK`. A throw undoes only its own level, and success merges
  into the open block, which can still be rolled back. pglet reads whether a block is open from the
  engine, so this holds however the `BEGIN` was written, with a leading comment included.

The savepoint rule suits a test harness that rolls back per test: open a `BEGIN` around each test, let
the code under test call `transaction()` normally, and roll the block back afterwards.

### Savepoints in SQL

`SAVEPOINT n`, `ROLLBACK TO [SAVEPOINT] n` and `RELEASE [SAVEPOINT] n` work as on Postgres:

- `ROLLBACK TO` keeps the savepoint it names, so you can repeat it.
- `ROLLBACK TO` also works in an **aborted** block. You can undo a failed statement and carry on with
  the block.

### Errors

A failed query rejects with an `Error` whose `.code` is the Postgres SQLSTATE, such as `'23505'` (the
`PgletDatabaseError` type). The db stays usable afterwards.

**Inside a transaction, an error aborts the block, as on Postgres:**

- Every later statement rejects with `25P02` (*current transaction is aborted, commands ignored until
  end of transaction block*) until the block ends, or until a `ROLLBACK TO` a savepoint.
- A `COMMIT` of the aborted block is a rollback. It resolves without an error, reports
  `command: 'ROLLBACK'`, and saves nothing.

So `BEGIN; INSERT …; <a duplicate-key INSERT>; SELECT 1; COMMIT;`, sent one statement at a time, leaves
0 rows, as on Postgres. End the block with `ROLLBACK` or `COMMIT`, with a leading comment if you like
(`/* trace */ ROLLBACK`).

`transaction(fn)` rolls back when `fn` throws. If `fn` **catches** the error of a failed statement and
returns normally, the transaction still commits nothing, because its `COMMIT` ends an aborted block.

### Errors from outside the engine

A JS exception can unwind a call from outside the engine's reach: the JS engine's own stack overflows,
a trap such as running out of memory, or page code has replaced a built-in the generated glue calls
(`Array.prototype.push`). After that, the module refuses every later call, on every instance, with an
`Error` named `PgletModulePoisoned` and no `.code`.

Importing the package again does not recover it: on Node, a second `import()` returns the module already
loaded. Restart the process, or run pglet in a `Worker` you can replace, since a Worker loads its own
copy.

Two related errors leave the db usable:

- A statement nested too deep for wasm is an ordinary SQL error: `54001` (*stack depth limit exceeded*),
  or `42601` (*expression nesting too deep*) for nested parentheses, calls and subqueries.
- A call made back into the module from JS that a statement is running, such as a replaced `Date.now` or
  a parameter's getter, is refused with an `Error` named `PgletReentrantCall`.

### Time

`now()`, `CURRENT_DATE` and the rest of the clock family read `Date.now()` when a statement runs. So you
can pin the database's time by replacing `Date.now` or the global `Date`, as a test runner's fake timers
do. It works before or after the first query, in every instance and fork, and the real clock returns when
you restore it. An open transaction keeps the time it started at, even if you move the clock under it.

A time read back as a `Date` is the millisecond `Date.now()` reported, in a `timestamp` or `timestamptz`
column of any precision from `(3)` up. `(0)` to `(2)` round it, as they round any time.

**Statements in the same millisecond still get different times.** `Date.now()` counts whole milliseconds,
so pglet adds a microsecond for each read of the clock within one. A statement that reads the clock makes
one read, and each `clock_timestamp()` makes another. At a pinned time, the first read is that time
exactly and the second is `…00.000001+00`. Two things follow for tests that pin the clock:

- **The second row is later than a `new Date()` you bind.** `created_at <= $1` matches the first row
  only. Compare with `<` against `$1::timestamptz + interval '1 millisecond'`.
- **Only the first five hundred reads in a millisecond differ.** From the five-hundredth on they tie, at
  `…00.000499+00`, until a statement reads the clock in another millisecond. Rows stamped with a tied time
  need a second column to order by, and a unique key over the time refuses them (`23505`).

The count is shared by every instance and fork in the process, so tests that pin the same instant share
the five hundred. Restoring the real clock restarts the count only when a statement next reads it.

On the real clock, a large statement that evaluates `clock_timestamp()` for every row can reach five
hundred reads in a millisecond. Its values then repeat, as PostgreSQL's own do.

### `close()`

`close()` runs everything queued before it, frees the wasm instance, and then resolves, so
`db.query(sql); await db.close();` keeps the write. You can call it more than once. Any other call after
it rejects with a clear error, not a wasm panic.

With a `transaction()` callback running, `close()` and `fork()` do the same thing:

- **Called from outside the callback**, they wait for that transaction to end.
- **Called from inside it**, they reject with `25001` and leave the instance as it was, since waiting
  there would deadlock.
- **In a browser** the two can't be told apart, so both reject while any callback is running.

A callback that is still running when an outside `close()` arrives can go on calling `db.query()`. Those
writes are queued and land before the instance is freed. The browser entry has no such exemption: if
`close()` was accepted before a callback began, that callback's `db.query()` rejects as closed, and is
reported as an `unhandledrejection` if nothing handles it. Await a running transaction there before you
close.

## Known differences from PostgreSQL

pglet aims to answer as PostgreSQL 18 does and to refuse loudly where it can't. These are the differences a test
suite is likely to meet: answers that differ with no error, and statements refused that PostgreSQL accepts.
The [ledger](https://github.com/fuzdev/pglet/blob/main/EDGES.md) records the rest, row by row.

### Answers that differ, with no error

#### Text and names

| SQL | pglet | PostgreSQL |
|---|---|---|
| `ORDER BY name`, `'a' < 'B'` | byte by byte, like the `C` collation: `B` before `a`, and `false` | by the database's locale: `a, A, b, B` under `en_US.UTF-8` |
| `'İstanbul' ILIKE 'istanbul'` | `false`: `lower('İ')` is two code points | `true` |
| `upper('ß')` | `SS` | `ß` |
| `lower` of a word-final `Σ` | `ς` | `σ` |
| `char(n)` | behaves as `varchar(n)`: unpadded, and trailing spaces count, so `'ab'` and `'ab '` are two keys | padded, and trailing spaces are ignored in comparisons |
| a string function or `LIKE` on an enum (`upper(status)`, `status LIKE 'a%'`) | works on the label | refused: needs `status::text` |
| a name longer than 63 bytes | kept whole | cut to 63 bytes |
| a lone `\r` in a `--` comment | part of the comment, which runs to the next `\n` | ends the comment |

- **Case mapping:** pglet uses Unicode's full case mapping. ASCII letters, and letters like `Ä`, fold the same.
- **Long names:** two names that differ only past the 63rd byte are two objects here, and one name in PostgreSQL,
  where the second `CREATE TABLE` is `42P07`. A long ORM-generated index or constraint name reads back longer.
- **Lone `\r`:** `DELETE FROM t -- note` + `\r` + `WHERE a = 1` deletes every row. A `\r\n` ends the comment on both.

#### Column names

An unaliased expression can get another name, so the row object's key differs. Give the column an alias (`AS n`).

| SQL | pglet | PostgreSQL |
|---|---|---|
| `SELECT (SELECT count(*) FROM t)` | `?column?` | `count`, the subquery's own column |
| `SELECT $1` | `$1` | `?column?` |
| `SELECT $1::int` | `$1` | `int4` |
| `SELECT NOT EXISTS (…)` | `exists` | `?column?` |
| `SELECT CASE WHEN … THEN 1 ELSE n END` | `case` | `n`, the `ELSE` column |

#### Some errors wait for a row

pglet reports these only when it evaluates them:

- a table name that doesn't exist, in a subquery or a `WITH` query
- some operators and functions applied to the wrong type (`text_col + 1`, `lower(int_col)`); a comparison
  (`text_col = 1`) is refused at once
- a bad constant in `UPDATE … SET`
- an aggregate in `RETURNING`

So a statement that PostgreSQL rejects can succeed here if the faulty part never runs: over an empty table, in a
subquery, `WITH` query or `CASE` branch that isn't reached, or after an `AND` / `OR` that its first half decides.
A misspelled table inside `EXISTS (…)` passes a test that runs it against empty tables, and
`WHERE false AND text_col + 1 > 0` passes whatever the table holds.

#### Sequences and settings with no effect

- **A sequence always counts up by 1** from its `START WITH`, or from 1 whatever `MINVALUE` says, and runs past any
  declared maximum. `INCREMENT BY`, `MINVALUE`, `MAXVALUE`, `CYCLE` and `AS smallint` / `AS integer` are accepted
  and ignored, as is an identity column's `INCREMENT BY`.
- **The read-only settings do nothing.** After `SET default_transaction_read_only = on`, or
  `SET transaction_read_only = on` inside a transaction, an `INSERT` succeeds where PostgreSQL refuses it (`25006`).
  `BEGIN READ ONLY` and `SET TRANSACTION READ ONLY` are refused (`0A000`).

#### `avg()` of an integer and `sum()` of a `bigint`

PostgreSQL returns a `numeric`, which arrives as a string. pglet does too when it is sure of the argument's integer
type. It usually is for a column of a table, a `VALUES` list, a derived table or a `UNION`, and for arithmetic over
those. When it isn't, `avg()` is a `number` computed in floating point, and `sum()` of a `bigint` is a JS `bigint`,
refused (`22003`) past its range. A cast (`avg(x::int)`) gives PostgreSQL's answer.

pglet isn't sure of:

- a column that a derived table defines by a window function
- `unnest` in a select list, or of an `ARRAY[…]` constructor in `FROM` (it is sure of a cast array there:
  `FROM unnest($1::int[])`)
- a `JOIN … USING` column merged from an `integer` and a `bigint`
- a recursive `WITH` query's column, where the recursive step selects an untyped `NULL`
- a `RETURNING` column of a data-modifying `WITH` query
- a catalog view's column (`information_schema`, `pg_catalog`)
- an outer query's column inside a correlated subquery
- a column defined by a scalar subquery over one of these
- a `COALESCE`, `CASE`, `greatest`, `least`, `nullif` or `ARRAY[…]` that holds one of these, or that holds arithmetic
  with an untyped `NULL`

One more case follows from this list. Take a `COALESCE`, `CASE`, `greatest`, `least` or `ARRAY[…]` that holds an exact
`avg()` or `sum()` beside float arithmetic over one of the columns above. It can return a `numeric` string where
PostgreSQL returns a float. If `y` is a `row_number()` column, `COALESCE(avg(x), max(y) * 1.5::float8)` over an
all-`NULL` `x` is the string `'3'`, where PostgreSQL returns the `number` `3`. The string keeps only fifteen digits
of the float. Cast the whole float side
(`(max(y) * 1.5::float8)::float8`) for PostgreSQL's answer.

#### `real_col IN (…)` can miss a row

`real_col = 0.1` is false for a row holding `0.1`, in PostgreSQL too. But given two or more constants, PostgreSQL
compares an `IN` list as `real`, and the row matches. pglet does the same only for a table's own column against
written constants (`real_col IN (0.1, 1.5)`).

pglet compares each item as `=` does, and misses the row, when:

- the list holds a parameter, an expression or a subquery (`real_col IN ($1, 0.1)`)
- the left side isn't a table's own column: `abs(real_col)`, a column of a subquery or a `WITH` query, or a column of
  the `FROM` table in an `UPDATE … FROM`
- the `IN` is in a `CHECK` constraint or a partial index's `WHERE`

Then `NOT IN` keeps the row, an `UPDATE` or `DELETE` filtered this way changes the wrong rows, and the `CHECK` fails
with `23514`. Cast every constant (`real_col IN ($1, 0.1::real)`). A `double precision` column is not affected.

#### `unnest(…)` beside another table in `FROM`

`unnest` can't read a table listed before it. `FROM t, unnest(t.tags) AS u` is refused (`42703`). Use
`FROM t CROSS JOIN LATERAL (SELECT unnest(t.tags) AS u) AS x`.

Inside a subquery, `FROM t, unnest(tags) AS u` looks for `tags` in the outer query instead. So does `unnest(t.tags)`, if
the outer query also reads `t` under that name. If the outer query has such a column:

- pglet **reads the outer row's array**, where PostgreSQL reads the subquery's `t`, if the subquery also names another
  outer column (`WHERE t.id < outer_table.n`) or is `LATERAL`.
- Otherwise the statement fails with an internal error (`XX000`).

#### Bound values and uncast literals

- **A `Date` bound to a text or `bytea` parameter is spelled differently.** It arrives as UTC with no zone
  (`2024-01-02 03:04:05.678`), where `pg` sends the process's local time with its offset
  (`2024-01-01T22:04:05.678-05:00`). The same goes for a `Date` inside an array bound to such a parameter. A `bytea`
  stores that text's bytes. Pass the string you mean.
- **An object with a `toPostgres` method bound to a text parameter** is sent as its JSON, where `pg` calls the method.
- **`nullif(col, $1)` with a fractional JS number** returns a `numeric` column's value as a `number`, and an `UPDATE`
  stores it so. PostgreSQL returns the column's own value. Cast the parameter (`$1::numeric`).
- **`bytea || '…'` and `bytea || $1` join as text** when the other side is an uncast string literal or a parameter.
  `'abcd'::bytea || 'ef'` is the text `\x61626364ef`, where PostgreSQL reads that side as `bytea` and answers
  `\x616263646566`. With both sides `bytea`, `||` is refused (`0A000`). Beside a `jsonb`, an uncast string, `NULL` or
  parameter is read as `jsonb`, as in PostgreSQL.

#### Other differences

- **A single `UPDATE` that shifts a unique column** (`SET position = position + 1`) can succeed where PostgreSQL
  reports a duplicate key, or the reverse. PostgreSQL's outcome follows its physical row order, which any earlier
  update of one of those rows changes, whatever column it set (`INSERT … ON CONFLICT DO UPDATE` included). pglet's
  doesn't.
- **Outside a transaction, `statement_timestamp()` equals `now()` in a query with parameters.** Through `pg`,
  PostgreSQL starts such a query's transaction a moment before it stamps the statement. Its `now()` is the earlier of
  the two, so a row that defaults one column to each gets two times, where pglet gives it one. Inside a `BEGIN` the two
  differ on both, though on pglet they can tie ([Time](#time)). `now() <= statement_timestamp()` holds on both, unless
  the clock is set back inside an open transaction.

### Refused where PostgreSQL accepts

#### Statements and schema

- **One statement per `query()` call.** `db.query('SELECT 1; SELECT 2')` is refused (`42601`) where `pg` runs both.
  Split a migration or seed file into its statements.
- **Only the `public` schema.** `CREATE SCHEMA` of any other name is refused (`0A000`). For drizzle's migrator, see
  [ORMs](#orms).
- **No plain index on one `jsonb` or array column.** `CREATE INDEX ON t (tags)` over a `text[]` or `jsonb` column is
  refused (`0A000`), where PostgreSQL builds a B-tree. `USING gin` works, and so do a `UNIQUE` or `PRIMARY KEY` on the
  column and an index that adds a second column.

#### Time zone, date style and string settings

The session time zone is always UTC, so a `timestamptz` converts to a date and renders as text in UTC. A test that
depends on another zone needs a real PostgreSQL. A `SET` that would change one of these settings is refused, through
`set_config` too:

| Setting | Accepted | Refused |
|---|---|---|
| `TIME ZONE` | `'UTC'` | any other (`0A000`), including a zero offset under another name (`'GMT'`, `0`) |
| `TIME ZONE INTERVAL '…' HOUR TO MINUTE` | | always (`42601`) |
| `DateStyle` | `'ISO, MDY'`, `'ISO'` | any other style (`0A000`), and some other spellings of the default (`'US'`, `'MDY, ISO'`) |
| `IntervalStyle` | `'postgres'` | any other (`0A000`) |
| `standard_conforming_strings` | `on` | `off` (`0A000`) |

A `RESET` of any of them is accepted, and so is setting one to `DEFAULT`.

#### Literals and parameters that need a cast

- **A string literal beside a computed value.** PostgreSQL reads a quoted literal as the other side's type. pglet
  refuses it beside a subquery, function or arithmetic expression whose result is not text: `42883` in a comparison
  (`WHERE now() > '2024-01-01'`, `abs(n) = '1'`, `WHERE (SELECT max(created_at) FROM t) > '2024-01-01'`), and `42804`
  in arithmetic (`n + '1'`). Cast the literal (`'2024-01-01'::timestamptz`, `'1'::int`).
- **Comparing a string literal with a plain column** works in a query (`WHERE n = '1'`, `n IN ('1', '2')`), and so
  does comparing one with an aggregate of a column (`HAVING max(n) = '1'`). Cast it in a `CHECK` constraint or a partial index's
  `WHERE` (`42883`), and as an array (`n = ANY('{1,2}')`, `0A000`).
- **A parameter on the left of `IN`.** `$1 IN (1, 2)` is refused (`42883`) when `$1` is the string `'1'` or a JS
  `bigint`, where PostgreSQL reads the parameter as an `integer` from the list. So is a string in
  `$1 IN (SELECT …)` or `$1 = ANY (ARRAY[…])`. Pass a JS `number`. (`col IN ($1, $2)` with strings works.)
- **A subquery's `unnest(arr)` over the outer row's array.** `(SELECT count(*) FROM unnest(arr) AS u WHERE u = 30)` is
  refused (`42883`), because pglet takes the column for `text`. Cast the array (`unnest(arr::int[])`). The outer
  table's own name works too (`unnest(outer_table.arr)`), but an alias of it doesn't (`FROM outer_table o` with
  `unnest(o.arr)`).

#### Bytes, objects and arrays as parameters

- **A byte view bound to a scalar parameter that is not `bytea` or text** is refused (`22023`). `pg` sends a view's
  bytes in the binary format, which PostgreSQL reads as that type's own binary layout (four bytes are an `int4`) or
  refuses (a `jsonb`). Inside a JSON value a view is serialized with it, on both: `{a: new Uint8Array([1])}` is
  `{"a": {"0": 1}}`.
- **An object bound to a `bytea` parameter** is refused (`22023`) unless it is a byte view or an array: an
  `ArrayBuffer`, a plain object, a `Map`, or an object with a `toPostgres` or `toJSON` method. An element of a
  `bytea[]` is the same. `pg` sends such a value's JSON, or what `toPostgres` returns, and PostgreSQL stores that
  text's bytes: `{}` for an `ArrayBuffer`. Wrap a buffer in a view (`new Uint8Array(buffer)`).
- **Arrays have one dimension.** A nested JS array bound to an array parameter is refused (`0A000`), where `pg` sends a
  two-dimensional array. So is a two-dimensional literal (`'{{a,b}}'::text[]`, or that string bound to an array
  parameter). A literal with explicit bounds is refused too (`'[1:2]={a,b}'`, `22P02`).
- **A `jsonb[]` parameter** has the same limit, so pass each JSON array as its JSON text (`[JSON.stringify([1, 2])]`).
  Both engines read that as one element.

#### `generate_series` in `FROM`

The `integer` and `bigint` series answer as PostgreSQL does, with a bound parameter too:
`INSERT INTO t SELECT g, … FROM generate_series(1, $1) g`. The limits are:

- **A series longer than 1 000 000 rows** is refused (`54000`). Seed in batches.
- **An argument that names a column or holds a subquery** is refused (`0A000`). PostgreSQL reads a column of an
  earlier table in the same `FROM`, or of an outer query, row by row.
- **A zero step** is refused (`22023`) even under `WHERE false` or `LIMIT 0`, where PostgreSQL does not run the series.
- **A parameter beside the series' column takes no type from it.** Write `$1::int`. Without the cast:
  - In `WHERE g > $1`, a JS number is compared as itself, `3.5` included, where PostgreSQL refuses `3.5` as an
    `integer`. A string is refused (`42883`).
  - `g + $1` returns JS `bigint`s, or `2.5, 3.5, …` when bound `1.5`, in a field declared `integer`.

#### The same refusal, another code

An integer out of range is refused on both, with different codes: `SELECT $1 + 1` bound to `2 ** 63` is `22P02` here and
`22003` in PostgreSQL.

## Not supported yet

These are PostgreSQL features that pglet has not built, and refuses rather than approximates. The list has the ones a
test suite, a migration or a seed file is likely to meet. The
[compatibility table](https://github.com/fuzdev/pglet/blob/main/docs/compatibility.md) and the
[ledger](https://github.com/fuzdev/pglet/blob/main/EDGES.md) have the rest.

`0A000` is *feature not supported*. Syntax pglet does not parse is a syntax error, `42601`. Each refusal below comes
before any row is read, so a statement over an empty table is refused too, except where an item says otherwise.

**Queries:**

- **`generate_series` beyond its integer form in `FROM`:**
  - in the select list (`SELECT generate_series(1, 3)`), `0A000`
  - the `numeric` and timestamp series, `0A000`
  - `LATERAL generate_series(…)`, `0A000`
  - `ROWS FROM (…)`, `42601`

  `FROM generate_series(1, 3) AS g` works
  ([with limits](#generate_series-in-from)). A recursive `WITH` counts in other types:
  `WITH RECURSIVE d(t) AS (SELECT '2024-01-01'::timestamp UNION ALL SELECT t + interval '1 day' FROM d WHERE
  t < '2024-01-03') SELECT t FROM d`.
- **`unnest(…)` in the select list of a query with a `FROM`** (`SELECT unnest(tags) FROM t`) — `0A000`.
  `SELECT x.u FROM t CROSS JOIN LATERAL (SELECT unnest(t.tags) AS u) AS x` works, and so does
  `SELECT unnest($1::int[])`.
- **An aggregate's `FILTER (WHERE …)`** — `42601`. Move the condition into a `CASE`:
  `count(CASE WHEN n > 10 THEN 1 END)`.
- **`array_agg`, `string_agg`, `json_agg`, `jsonb_agg`, `jsonb_object_agg`** — `0A000`.
- **`bool_and`, `bool_or`, `every`** — `0A000`. `min(b::int) = 1` and `max(b::int) = 1` answer as `bool_and(b)` and
  `bool_or(b)` do, `NULL` over no rows included.
- **Window functions other than `row_number`, `rank` and `dense_rank`** — `lag`, `lead`, `first_value`, `ntile`
  and an aggregate with `OVER` (`sum(n) OVER (…)`, `count(*) OVER ()`) are `0A000`. A frame (`ROWS BETWEEN …`) on one
  of the three that work is `42601`. A correlated subquery answers the running total:
  `(SELECT sum(n) FROM t t2 WHERE t2.id <= t.id)`.
- **Array subscripts and slices** (`a[1]`, `a[1:2]`) and `ARRAY(SELECT …)` — `42601`. Membership tests work:
  `x = ANY (a)`, `a @> ARRAY[x]`.
- **Array functions** (`array_length`, `cardinality`, `array_append`, `array_position`, `array_to_string`,
  `string_to_array`) — `0A000`.
- **`||` on an array** — `0A000`, with these exceptions:
  - Beside an uncast literal (`a || '{9}'`) it is `42883`, unless the array is a `text[]`.
  - With an `ARRAY[…]` constructor on one side, it is raised only when a row is evaluated. Written to an array column,
    it is `42804` instead, before any row.
- **Row values** — `(a, b) = (1, 2)` and `(a, b) IN ((1, 2))` are `42601`, `ROW(1, 2)` is `0A000`. Compare column
  by column.
- **`= ANY (SELECT …)` and `> ALL (SELECT …)`** — `42601`. `IN (SELECT …)` works.
- **`LATERAL` before a function or a `VALUES` list, or under a `RIGHT` / `FULL` join** — `0A000`.
  `CROSS JOIN LATERAL (SELECT …)`, `, LATERAL (SELECT …)` and `LEFT JOIN LATERAL (SELECT …) ON true` work.
- **`DELETE … USING`** — `42601`. `DELETE … WHERE id IN (SELECT …)` works.
- **`VALUES (1), (2)` as a statement of its own** — `0A000`. `SELECT * FROM (VALUES (1), (2)) AS v(x)` works.
- **`FETCH FIRST n ROWS ONLY`** — `42601`. `LIMIT` works.
- **`COLLATE` with any collation but `"C"`, `"POSIX"`, `ucs_basic` and `"default"`** — `42704`. Text compares byte by
  byte under each of the four, as it does without a `COLLATE`.
- **Regular expressions** — `LIKE` and `ILIKE` work. The rest:
  - `~` and `!~` take only a pattern of `^` followed by literal characters (`s ~ '^ab'`). Any other pattern is
    `0A000`, raised when a row is compared.
  - `~*` and `!~*` are `42883`.
  - `SIMILAR TO` is `42601`, or `42804` in a `WHERE` on a column that isn't boolean.
  - `regexp_replace` and `regexp_matches` are `0A000`.

**Functions** — each `0A000` unless noted:

- **Strings:** `format`, `encode`, `repeat`.
- **Numbers:** `div`, `setseed`. `random(min, max)` is `42883`, and `random()` works. A `numeric` raised to a
  non-integer `numeric` power (`2.0 ^ 0.5`, `power(2.0, 0.5)`) is raised when it is evaluated.
- **Time:** `to_timestamp`, `age`. `AT TIME ZONE` with a zone other than `'UTC'` is raised when a row is evaluated.
- **JSON:** `jsonb_set`, `jsonb_array_elements`, `jsonb_typeof`, `jsonb_array_length`, `jsonb_build_array`,
  `row_to_json`, `json_build_object`. `jsonb - 'key'` is `42804`, raised when a row is evaluated. These work: `->`,
  `->>`, `#>`, `#>>`, `?`, `@>`, `jsonb || jsonb`, `jsonb_build_object` and `to_jsonb`. In the select list,
  `to_jsonb(t)` over a `FROM` item works too, and so does the row's text, `t::text`.
- **Advisory locks:** the `try` forms (`pg_try_advisory_lock`, `pg_try_advisory_xact_lock` and their `_shared` forms)
  and the session-level shared forms (`pg_advisory_lock_shared`, `pg_advisory_unlock_shared`). `pg_advisory_lock`,
  `pg_advisory_unlock`, `pg_advisory_xact_lock` and `pg_advisory_xact_lock_shared` work.
- **Server:** `pg_sleep`, `pg_notify`, `txid_current`.

**Schema:**

- **`CREATE TABLE … AS SELECT`** and **`SELECT … INTO`** — `42601`. Create the table, then `INSERT INTO … SELECT`.
- **Views, materialized views, domains, functions, procedures, triggers, roles, temporary and unlogged tables** —
  each `CREATE` is `0A000`.
- **`DO` blocks** run plain SQL statements only: PL/pgSQL's `IF` and `PERFORM` are `42601`, `DECLARE` is `0A000`.
- **Renames** — renaming a `NOT NULL` constraint is `0A000`, and so is every `ALTER INDEX` operation but
  `RENAME TO`. `ALTER TABLE … RENAME TO`, `RENAME COLUMN` and `RENAME CONSTRAINT`, and `ALTER INDEX … RENAME TO`
  work.
- **`ALTER COLUMN … TYPE`** — `0A000`. `SET NOT NULL`, `DROP NOT NULL`, `SET DEFAULT`, `ADD COLUMN` and
  `DROP COLUMN` work.
- **Generated columns** (`GENERATED ALWAYS AS (…) STORED`) — `0A000`. Identity columns work.
- **`PARTITION BY`, `(LIKE other)`, `EXCLUDE`, a constraint's `DEFERRABLE`, an index's `INCLUDE (…)`** —
  `42601`; an index `USING hash` and a foreign key's `NOT VALID` are `0A000`. `CHECK … NOT VALID` and
  `VALIDATE CONSTRAINT` work.
- **A foreign key's `SET DEFAULT` action and `MATCH FULL`** — `0A000`. `ON DELETE SET NULL (col)`, with a column
  list, is `42601`.
- **Composite types** (`CREATE TYPE … AS (…)`) — `0A000`. Enum types work.
- **An array of an enum** (`status[]`), as a column type or a cast — `42704`. Use `text[]`.
- **The `json`, `citext`, `inet`, `money`, `xml`, range (`int4range`) and geometric (`point`) types** — `42704`.
  `jsonb` works. Full-text search (`to_tsvector`) is `0A000`.

**Statements:**

- **`EXPLAIN`, `ANALYZE`, `VACUUM`, `LISTEN`, `NOTIFY`, `PREPARE`, `EXECUTE`, `DECLARE … CURSOR`, `LOCK TABLE`,
  `MERGE`** — `42601`. Bound `$1` parameters work, and so does `INSERT … ON CONFLICT`.
- **`COPY … FROM STDIN` and `COPY … TO STDOUT`** — `0A000`: the adapter has no copy stream.

## Caveats

- In-memory, single connection (one writer). `fork()` is in-memory only.
- `gen_random_uuid()` and `random()` draw their bits from `Math.random()`, which is not a cryptographic source:
  fine for test ids and seed data, not for secrets.
- A Postgres-*dialect* subset — see *Not supported yet*, above, and the
  [pglet compatibility table](https://github.com/fuzdev/pglet/blob/main/docs/compatibility.md).

## License

0BSD — the package's `LICENSE` file.
