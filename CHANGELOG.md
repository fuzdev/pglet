# pglet changelog

Covers `@fuzdev/pglet-wasm`, the npm package published from this repo, at the
`Cargo.toml [workspace.package]` version.

Pending changes go under `## Unreleased`, whose next line declares the release's level
(`<!-- bump: patch|minor|major -->`). `npm run publish:npm -- --wetrun --bump <level>`
requires `<level>` to repeat it and a non-empty section, then stamps the section as the
released version under a fresh `## Unreleased` declaring a patch.

## Unreleased
<!-- bump: patch -->

- perf: an `EXISTS` / `NOT EXISTS` stops at its first match where nothing past it can be
  seen: a filter over one table that cannot fail (column comparisons, `IS [NOT] NULL`),
  correlated or not, in a sub-select whose target list is dropped (below); no answer changes,
  and a filter that can fail still runs over every row
- perf: such an `EXISTS` also reads its input only to that first match: the table scan or
  equality index probe below the filter hands its rows over one at a time instead of reading
  them all first, on the package's B+tree store, inside a transaction block too. An `EXISTS` over a bare table or equality probe, with no filter
  (`EXISTS (SELECT 1 FROM t)`, `NOT EXISTS (SELECT 1 FROM g WHERE g.k = o.id)` over an index
  on `g.k`), now reads only its first row the same way
- fix: an `EXISTS` / `NOT EXISTS` no longer evaluates its sub-select's target list, `ORDER
  BY`, `DISTINCT` or a `GROUP BY` with no aggregate where PostgreSQL drops them, so
  `EXISTS (SELECT 10 / v FROM t)` answers `t` over a row with `v = 0` (was `22012`); a
  sub-select PostgreSQL keeps whole (an aggregate, `HAVING`, an `OFFSET`, `LIMIT 0`, a
  `FOR UPDATE` over a table, a `FOR UPDATE OF` list) still runs whole. A list is dropped
  only where pglet types all of it before running the query — literals, columns of user tables,
  casts of a string literal, comparisons, `+ - * /` over numbers and `%` over integers and
  `numeric` — so a list holding a function call, a cast of a column, a scalar subquery or
  a `$N` parameter is still evaluated and still refuses as before (`lower(v)` over an
  `int` is `42883`, as in PostgreSQL)

## 0.4.0

- feat: `ALTER INDEX … RENAME TO` (was `42601`), and `ALTER TABLE … RENAME TO` over an index
  (was `42809`): a `PRIMARY KEY`'s or `UNIQUE`'s constraint takes the index's new name;
  every other `ALTER INDEX` operation is `0A000`, and `42809` over a table or a sequence
- feat: `ALTER TABLE … RENAME CONSTRAINT` (was `0A000`) for a `CHECK`, `FOREIGN KEY`,
  `PRIMARY KEY` or `UNIQUE`, the last two renaming their index; a `NOT NULL` stays `0A000`
- fix: a `DELETE`'s target takes an alias, `AS` or bare (`DELETE FROM t AS d WHERE d.k = 1
  RETURNING d.*`, was `42601`), which hides the table's own name as `UPDATE`'s does
- feat: a subquery in an `UPDATE`'s `SET` (`SET b = (SELECT max(v) FROM g WHERE g.k = t.id)`)
  and in an `UPDATE … FROM`'s `WHERE` (was `0A000`), reading the statement's snapshot
- fix: an aggregate in a write's subquery whose arguments name only the write's columns is
  `42803`, as on 18.7 (`UPDATE t SET b = 1 WHERE a = (SELECT max(t.a) FROM g)` updated
  every row, and the `DELETE` deleted every row)
- perf: the plan cache holds a statement text up to 16 KiB (was 4 KiB), so a long query a
  suite repeats is parsed once per database
- perf: a fork on the same thread shares its base's plan cache (the in-process embed and
  wasm), so a statement every fork of a migrated base runs (a test suite's per-test check)
  is parsed once rather than once per fork; a server's forks, each on a thread of its own,
  keep a cache each
- perf: a full plan cache drops its least recently used statements instead of emptying, so
  a statement a suite repeats outlives the one-off ones run between its runs
- perf: an uncorrelated subquery runs once per statement, on first use, as 18.7's
  initPlan does (it ran once per row), and an `IN` set of integers, `boolean`, `text`,
  `bytea`, `uuid`, `date`, `time` or timestamps is indexed: an `IN (SELECT …)` in a
  write's `WHERE` costs one run and a lookup per row, and a volatile call inside one
  (`(SELECT random())`) is drawn once
- perf: a subquery's equality on an enclosing query's column probes the subquery's index
  (`EXISTS (SELECT 1 FROM g WHERE g.parent_id = p.id)`), where it scanned the table once
  per enclosing row
- fix: inside a write, an index probe in a subquery (or an `INSERT … SELECT` source) is
  taken only where the conditions it leaves can't fail, as the write's own target probe
  already was: `DELETE … WHERE NOT EXISTS (SELECT … WHERE <a failing leaf>)` deleted rows
  where 18.7 refuses; a `WITH` that writes holds its read-only entries and its `SELECT`
  body to the same rule
- perf: inside a write, a subquery's index probe keeps a comparison of its own column with
  an enclosing query's (`DELETE … WHERE EXISTS (SELECT 1 FROM g WHERE g.pid = p.id AND
  g.x = p.x)`), where it scanned the table once per target row, when the two columns'
  types have an operator
- fix: an aggregate naming only a write's columns is `42803` however deep in the write's
  subqueries it sits (`DELETE FROM t WHERE EXISTS (SELECT 1 FROM g WHERE (SELECT max(t.a)
  FROM h) > 0)` deleted every row)
- fix: a whole-row aggregate of a write's target in its subquery (`count(t.*)`) is `42803`,
  as a column of it is (`DELETE FROM t WHERE (SELECT count(t.*) FROM g) = 2` deleted
  every row)
- fix: a scalar subquery answering more than one row is `21000 more than one row returned
  by a subquery used as an expression`, as on 18.7 (was `0A000`)
- fix: a GIN index over `jsonb` keys an object key or string past 125 bytes by its hash, as
  PostgreSQL's `jsonb_ops` does: a string over about 4 000 characters is indexed (was
  `54000`), and long strings many rows share no longer slow every later write to the
  database; a store written by an earlier version is refused at open (store format `PGMX`)
- fix: a delete that empties an index or table page removes the page, and the levels near the
  root that no longer divide anything, so a database that had many rows under long keys
  has as shallow a tree after `DROP TABLE`, `TRUNCATE` or a `DELETE` of them all as before
  (each emptied page stayed for good, and every later write copied a path as deep)
- perf: an index over long values that differ early keeps a shallow tree, its pages divided by
  the shortest value that separates them rather than by whole values
- feat: `COLLATE "C"`, `"POSIX"`, `ucs_basic` and `"default"` on a column, in an expression,
  and on an index or `ON CONFLICT` key (was `42601`); a column keeps its collation in a dump
  and in `information_schema.columns`, which gains the three collation columns; any other
  collation is `42704`
- fix: a declared constraint name a `NOT NULL` already holds is `42710` at `ADD CONSTRAINT`,
  `RENAME CONSTRAINT`, an index rename, `ADD COLUMN` and `CREATE TABLE` (was accepted)
- fix: a `$N` held only by a `WITH` query nothing reads is counted and typed from its cast,
  as 18.7 analyses every `WITH` query (the native server refused any binding with `08P01`,
  and wasm refused an object or array value)
- fix: a `$N` beside an arithmetic operator takes 18.7's resolved type (`$1 + 1` is `int4`,
  `price * $1` is `numeric`), so `COALESCE(price * $1, 0)` no longer answers at the wrong
  scale; through wasm a fractional number bound to `$1 + 1` is now refused at `int4`, as
  on 18.7, where it was answered as a float
- fix: an arithmetic operator over an unknown operand is typed as 18.7 types it, in
  parameter inference and the declared column types alike (`real * NULL` is `real`,
  `date - NULL` is `integer`, was `date`); through wasm `n ^ $1` bound a fraction is now
  `0A000`, pglet refusing a fractional `numeric` exponent, where it was answered as a float

## 0.3.0

- feat: `WITH ORDINALITY` on a `FROM`-clause `unnest(…)` or `generate_series(…)`: a last
  `bigint` column numbering the rows from 1, named `ordinality` unless the alias list names
  it — `unnest($1::text[]) WITH ORDINALITY AS h(hash, ord) … ORDER BY h.ord` (was `42601`)
- feat: `to_regclass(text)`, answering the relation's name as `::regclass` does (`text`, where
  PostgreSQL answers a `regclass`), or NULL where no table, index or sequence answers;
  `to_regclass('public.t') IS NOT NULL` is the existence probe (was `0A000`)
- feat: a `SELECT` with no `FROM` takes a `WHERE`, `GROUP BY` or `HAVING` over its one row —
  `INSERT INTO t SELECT 1, 'x' WHERE NOT EXISTS (…)` writes its row or none (was `42601`);
  a bare `SELECT *` with no `FROM` is `42601`, as in PostgreSQL (was `0A000`)
- feat: `ALTER TABLE … ALTER COLUMN … DROP NOT NULL` (was `0A000`); a primary-key column is
  refused `42P16` and an identity column `42601`, as in PostgreSQL
- feat: `LATERAL (SELECT …)` in `FROM` — `CROSS JOIN LATERAL`, the comma form, `JOIN LATERAL …
  ON` and `LEFT JOIN LATERAL … ON`, the subquery naming the items before it and run once per
  row of them (was `42601`); `LATERAL` before a function or a `VALUES` list, or under a
  `RIGHT`/`FULL` join, is `0A000`
- feat: `FOR UPDATE NOWAIT` (and the other strengths') answers as a plain locking read does
  (was `0A000`); in a statement that writes, beside a locking item without it, or in a `DO`
  body it stays `0A000`
- feat: `FOR UPDATE SKIP LOCKED` (and the other strengths') answers as a plain locking read
  does (was `0A000`); the package has one connection, so nothing is ever skipped
- feat: `ALTER TABLE … RENAME TO` (was `0A000`): the table's rows, indexes, constraints,
  referencing foreign keys and owned sequences follow it, keeping their own names
- feat: `ALTER TABLE … RENAME [COLUMN] … TO …` (was `0A000`): the column's `CHECK`s, index
  keys and predicates, and foreign keys on either side follow it
- feat: `ALTER TABLE … ADD CHECK … NOT VALID` and `VALIDATE CONSTRAINT` (was `42601`); a
  store written by an earlier version is refused at open (store format `PGMW`)
- feat: an aggregate or a window function in a `SELECT` with no `FROM` — `SELECT count(*)`,
  `INSERT INTO t SELECT max(…)` — answers over one row (was `0A000`)
- fix: `'s'::regclass` names a sequence, as `to_regclass` does (was `42P01`)
- feat: `to_jsonb(value)`, and `to_jsonb(t)` over a FROM item `t` in a select list — the row
  as a JSON object keyed by column name, `SELECT to_jsonb(t)::text FROM (…) t` (was `0A000`
  and `42703`); a whole-row reference elsewhere stays `42703`
- fix: `jsonb_build_object` renders a timestamp in ISO 8601 (`"…T…+00:00"` for a
  `timestamptz`) and an array as a JSON array, as PostgreSQL does (was the text output, as a
  string)
- feat: `make_interval(years, months, weeks, days, hours, mins, secs)`, by position or by
  name — `make_interval(hours => $1)`, `make_interval(years := 3)` (was `0A000` and `42601`);
  a named argument to any other function is `42883`
- feat: `jsonb || jsonb` — two objects merge, anything else appends (was `0A000`); an uncast
  string, `NULL` or `$N` beside a `jsonb` reads as `jsonb` (was joined as text)
- feat: `decode(text, 'hex' | 'base64' | 'escape')` (was `0A000`)
- feat: a whole-row cast to `text` in a select list, `SELECT t::text FROM t` — the row's text
  output, `(1,"x y",)` (was `42703`)
- feat: a statement that writes after a data-modifying `WITH` it reads — `WITH c AS (INSERT …
  RETURNING id) INSERT INTO child SELECT id … FROM c` (was `0A000`); the shapes whose order
  could differ from PostgreSQL's stay `0A000`
- fix: `FROM ONLY t`, `UPDATE ONLY t` and `DELETE FROM ONLY t` (and `ONLY (t)`) read `t`,
  which no table inherits from (were `42P01` and `42601`); `ONLY` is no table name or alias

## 0.2.1

- feat: `pg_advisory_xact_lock_shared`, over a `bigint` or two `integer`s, answering where
  `pg_advisory_xact_lock` does and taking the same lock. On the package's one connection
  every call is granted; across connections a shared and an exclusive holder of a key wait
  on each other as on Postgres, and two shared holders wait on each other too, where
  Postgres grants both. `pg_try_advisory_xact_lock_shared` is still refused `0A000`

## 0.2.0

- the package no longer claims Deno support: the README and the `db.js` and `index.d.ts`
  comments name Node and Bun as the runtimes the Node entry serves
- the statement-depth limit is 1 300 levels (was 2 000): a statement nested deeper is refused
  `54001`. Re-measured on Node's V8 under both tiers and on Bun's JavaScriptCore, the
  shortest stack edge (Bun's, 2 001 levels) left 2 000 too little margin; 1 300 is under
  two thirds of it
- feat: `ALTER TABLE … DROP CONSTRAINT [IF EXISTS]` for foreign keys and `CHECK`s, alone or
  in a list; a primary key, `UNIQUE` or `NOT NULL` constraint is still refused `0A000`
- fix: `ALTER TABLE t* …` (the inheritance star) no longer reports success and does nothing
- feat: session-level advisory locks — `pg_advisory_lock`, `pg_advisory_unlock` and
  `pg_advisory_unlock_all`, over a `bigint` or two `integer`s, counted per key and held until
  the last unlock or the session ends; an unlock of a key not held answers `false`. A call
  now answers in the statement's own select list over any `FROM`, `WHERE` or CTE, once per
  row, `pg_advisory_xact_lock` included. kysely 0.28.19's `Migrator`, whose stock Postgres
  adapter takes its lock this way, runs through `@fuzdev/pglet-wasm/kysely`. The `try_`
  forms are still refused `0A000`
- feat: `set_config('lock_timeout', value, is_local)` applies as `SET` / `SET LOCAL` do
  (was refused `0A000`)
- the dialect target is PostgreSQL 18.7 (was 18.6): `server_version` reports `18.7` and
  `server_version_num` `180007`, and `right(s, -2147483648)` answers the empty string, as
  18.7 does (was the whole string)

## 0.1.2

- fix: on Node, Deno and Bun, a `transaction()` called while another one's callback runs
  queues behind it instead of being rejected; only a call from inside a running callback is
  refused, as nested. `fork()` and `close()` called from outside a running callback no longer
  reject either: the fork branches after that transaction ends, and the close waits for it —
  and for any `db.query()` the callback still makes — before freeing. Called from inside one,
  `fork()` and `close()` still reject `25001` rather than deadlock. The browser entry, which has no
  `AsyncLocalStorage`, still refuses all three while any callback runs
- the license is now 0BSD (was MIT)

## 0.1.1

- fix: a `$N` compared with an aliased join column under `FOR SHARE` / `FOR UPDATE` is
  typed from the column, not `text`
- feat: `pg_column_size`, exact where pglet knows the stored bytes, `0A000` elsewhere

## 0.1.0

- first publish of `@fuzdev/pglet-wasm`: the in-memory wasm engine with the
  `create_pglet_db` adapter, a kysely dialect at `./kysely`, and drizzle support
  through its `node-postgres` driver
