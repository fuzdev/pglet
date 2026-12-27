# B+tree Storage

**Status:** CoW B+tree is the primary storage engine. Persistence is a single crash-safe
layout — `DoubleMetaStore` over a `BlockIo` — shared by native (over a file) and browser
(over an OPFS handle); there is **no WAL**.

This file is the on-disk format and the rules a change here can break. What each type and
method does is its doc comment. Where to read first:

- **Transactions, savepoints, the writer, vacuum, recovery**: `docs/storage.md` at the
  repo root, then `wrapper/transaction.rs`
- **Reads and writes of the tree, snapshots, the seqlock, collection**: `cow.rs`
- **The meta slots, the free-list chain, a refused write, the page cache**:
  `double_meta.rs`, `page_cache.rs`
- **The bytes themselves**: `key.rs` for keys, `page.rs` for pages and where one splits,
  `system.rs` for catalog chunks, table meta and the free-list and retired-log page bodies
- **What a row's index key is**: `../index_keying.rs`, and the repo's `docs/indexes.md`
- **Tests**: `docs/storage.md` § Open limits and the durability instruments;
  `crates/pglet/tests/double_meta.rs` holds a commit to two fsyncs, and `page_fit.rs` and
  `large_value.rs` beside it drive the split and the overflow chains through SQL

The browser's OPFS `BlockIo` (`OpfsBlockIo`) lives in the `pglet_wasm` crate, behind its
opt-in `opfs` feature; `DoubleMetaStore` works over any `BlockIo` (it holds a
`Box<dyn BlockIo>`), so the same store runs on both targets.

## Key Design

- **BtreeKey**: **variable-length**, byte-comparable, over a single keyspace with a
  leading discriminant byte. Three kinds share one tree (one `root`), so the MVCC seqlock
  covers index + system state with no new roots/snapshots (`key.rs`):
  - **Data row** (`0x00`): `[0x00][table_id: u32 BE][row_id: u64 BE]`
  - **Index entry** (`0x01`): `[0x01][index_id: u32 BE][escaped value … 0x00 0x00]
    [row_id: u64 BE]` — a secondary-index entry with an empty stored value. The value is
    **order-preserving escape-terminated** (FoundationDB/Cockroach style:
    `0x00`→`0x00 0xFF`, terminate `0x00 0x00`), so byte-order == value-order even across
    different value lengths.
  - **System entry** (`0x02`): `[0x02][sub-kind: u8][id: u32 BE]` — 6 bytes; the
    catalog/table state, kept in the tree rather than the meta slot so it is atomic with
    the data it describes. Sub-kind `0x00` = a **catalog chunk** (`id` = chunk index): a
    slice of at most `CATALOG_CHUNK_SIZE` bytes of the postcard `Schema` blob — stored out
    of line like any long leaf value — reassembled on open. Sub-kind `0x01` = **table
    meta** (`id` = `table_id`): `(name, next_row_id)` — the table directory and its row-id
    counter in one entry. `SYS_TABLE` rides the data batch (insert / create / txn commit)
    so the directory + row-id counter persist in the same root swap and fsync as the rows;
    `SYS_CATALOG` is written by `commit_metadata` only when the catalog bytes it is handed
    changed — a DDL, a sequence draw (a `SERIAL` default's included), or a `setval` —
    keeping an autocommit `INSERT` that draws none at two fsyncs; a store built for one
    connection is handed none and writes none.
- The backend-independent row→key-bytes / row-in-index / parse logic lives **once** in
  `pglet_storage::index_keying::IndexKeying`, embedded by both the B+tree `IndexDef`
  (which adds `table_id`) and the in-memory one (which adds `entries`), so the two
  backends compute an index key through one implementation. Each composite-key segment
  carries a **presence tag** (`0x00` NULL / `0x01 ++ value bytes` present) so a NULL key
  stays distinct from an empty-but-present value (`''`, empty bytea).
- Index defs are **not persisted in the meta slot** — on reopen the catalog re-registers
  each through `reattach_index` (`Database::reattach_persisted_indexes`), which restores
  the in-memory def and the table's index set and writes nothing: the entries are already
  in the tree, so there is no back-fill. Both the native and the OPFS reopen paths must
  call it. The same step seeds the host's OID counter past the greatest index id the tree
  holds an entry under (`BtreeStorageWrapper::index_id_floor`): a band a dropped or
  rolled-back index left in a saved tree is under no catalog index, and must not be handed
  to a new one. It also forgets a `SYS_TABLE` name the catalog lacks
  (`BtreeStorageWrapper::forget_tables`).
- An entry being **added** is keyed through `IndexKeying::encode_row_entries`, which
  refuses it `54000` where 18.6 would for its size (`pglet_sql::executor::index_row`) and
  where its key would not fit an internal page as a separator (`MAX_KEY_LEN`) — on the
  insert, update and new-index back-fill paths of both backends (a rebuild re-derives
  entries already sized), inside a transaction at the statement; retracting an entry keys
  through `encode_row_keys` (`docs/indexes.md` § An index entry is sized as 18.6 sizes
  it).
- **No version in key**: MVCC via root versioning
- **Single-writer**: Writes serialized via Mutex
- **Lock-free reads**: the `(root, version)` pair is published and read through a
  **seqlock** (a `generation` counter), so a snapshot never observes a torn pair.
  `publish_root` is the sole mutation point, so no publish site can drift.
- Range scans traverse the tree structure rather than following leaf `next` pointers. Leaf
  chains are not maintained in CoW mode because updating a leaf would require CoW-ing all
  preceding leaves to update their `next` pointers (O(n) cost).

## Page Layout

- **Size**: 4KB (the `PAGE_SIZE` constant)
- **Header**: 32 bytes (page_id, flags, count, next/reserved, checksum)
- **Types**: Free, Internal, Leaf, Overflow
- **Variable-length keys**: each on-page key is **length-prefixed** with a `u32`
  (Internal: `[key_len][key][child]`; Leaf: `[key_len][key][value_len][value]`).
- **Overflow chains**: a leaf value whose postcard encoding is over `INLINE_VALUE_MAX` (a
  quarter page), or whose entry would not fit a page with it inline, is stored **out of
  line** — a chain of `Page::Overflow` pages, each carrying up to `DATA_SIZE` bytes of the
  encoding (`count` is the payload length, `next_or_reserved` the next link) — and the
  leaf holds an `OverflowRef`: a value length of `OVERFLOW_TAG` (`u32::MAX`, which no
  inline value reaches) followed by the head page and the total length. Per entry, not per
  column: a row is materialized whole anyway, so a chain carries the whole row. The chain
  is written by `apply_batch` into its working set (`write_chain`) and so is put, fsynced
  and published with the leaf that references it; a delete or a replace **releases** it
  (`release_chain`). A read and a release walk the chain the same way (`walk_chain`): the
  chain must be exactly `OverflowRef::page_count` links, full but the last, the last
  ending the chain, and the walk is bounded by the store's **allocation counter**, not by
  the reference — a reference claiming more links than the store has allocated pages is
  refused before a link is read, every link must be a page id below `next_page_id`, and a
  revisited link is a cycle — so a damaged reference or link cannot make the walk visit a
  page twice. That bound is the meta slot's word, so it holds because open checks the
  word: a slot whose `next_page_id` is past the last page the store can address, or whose
  `root`, `freelist_head` or `retired_head` is at or past its `next_page_id`, is refused
  as a torn slot is (the other slot is read, or open fails), and `page_offset` refuses any
  id past that last page — so two ids are two pages, and no id wraps onto another's bytes.
  A link two chains share, released in **different** batches, is not caught — the store
  trusts that each page has one referrer. A chain is shared between the leaf versions that
  reference it and between a store and its fork, both by id; it is never mutated.
- **No empty leaf, one depth**: a delete that empties a leaf drops it and any ancestor
  left naming no child (`remove_child_ws`). An ancestor left naming one child stays, as a
  split's single-child piece does: that keeps every leaf at one depth, and leaves a page
  with room for the next separator. A batch that removed a page then takes out each level
  near the root whose every page names one child (`drop_idle_levels_ws`), whole, so the
  depth stays one. Letting a single child replace its page alone was tried and is wrong: a
  later fill splits a shallow leaf straight into the root, and each fill and drain adds a
  level. Pages that merely run low are not merged.
- **Byte-aware split**: because keys vary in length, *whether* a node splits is
  **byte-budgeted** (`leaf_entries_fit` / `internal_entries_fit` measure the serialized
  page against `DATA_SIZE`), with a hard `MAX_ENTRIES_PER_PAGE` count cap as a secondary
  bound, and so is *where*: `split_points` takes the most byte-balanced two-way cut when
  one fits and otherwise fills pieces greedily left to right, so a node splits into as
  many pieces as it takes for each to fit — a two-way cut cannot always, once an entry is
  over half a page. An internal node promotes the entry at each cut, so a piece may hold
  only its `first_child`, and the root grows as many levels as its separators need in one
  batch. A leaf split's separator is cut to the shortest key that divides the two leaves
  (`BtreeKey::separator`), which is why an internal key may be no entry's. What makes
  every piece fit is `apply_batch`'s up-front refusal of an entry that does not fit a page
  alone and of a key over `MAX_KEY_LEN` (4 044 bytes — the most an internal page can carry
  as a separator beside its `first_child`). **Neither page store accepts a page that does
  not fit**: `CowPageStore::put` checks the size it never serializes (`Page::check_fits`),
  `Page::serialize` bounds every write and returns `PageStoreError::Overfull`, and
  `apply_batch` hands a commit's pages to `PageStore::put_batch`, which checks every page
  before it stores any, so a refusal leaves no page written.
- **On-disk format (v32)**: the meta magic is `PGMX`. A bump takes the next magic and a
  magic is never reused (`META_MAGIC`'s doc states the rule; the next is `PGMY`); the
  ledger of the bumps since `PGM7` is `docs/storage.md` § Store versioning. Reopen rejects
  every superseded magic loud (`double-meta: stale on-disk format …`) — re-bootstrap dev
  DBs. When the *meaning* of persisted bytes changes, that is a format break even though
  every byte still parses. Postcard is positional and non-self-describing, so a **new
  field** on a persisted struct is never backward-compatible — `#[serde(default)]` does
  nothing for it (that attribute only helps self-describing formats). Adding a field to
  anything reachable from `Schema` is a magic bump, every time. A compatibility branch
  that answers differently from the code it stands in for is not compatibility.
- **The planner `Expr` enum's variant *order* is on-disk format.** The catalog stores
  CHECK predicates, column `DEFAULT` expressions, index key expressions, and index partial
  predicates as postcard-encoded `Expr`, and a serde-derived enum encodes its variant as a
  **positional** index — so inserting a variant anywhere but the end shifts every later
  tag and an existing store silently decodes persisted expressions as the wrong variant.
  New variants go **last**, and `expr_postcard_variant_tags_are_pinned`
  (`planner/expr.rs`) fails if one doesn't. The same holds for every enum an `Expr` can
  hold (`StringFunc`, `MathFunc`, `BinaryOp`, `BuiltinFn`, `Literal`, and `pglet_core`'s
  `Value` and `JsonbValue` among them), which
  `expr_sub_enum_postcard_variant_tags_are_pinned` and
  `builtin_fn_postcard_variant_tags_are_pinned` pin. The field order of a struct an `Expr`
  holds is on-disk format too, and no test pins it. `TypeOid` is exempt by design — it
  encodes as its numeric OID, so it can be reordered freely; `Expr` has no such external
  numbering. A variant that must move needs a magic bump, which turns the silent misdecode
  into a loud stale-format error.

## Single-file durable layout (`double_meta.rs`)

Persistence is a single file holding two fixed metadata slots followed by the CoW data
pages. A commit:
1. writes the new CoW pages (`put`) — including the `0x02` system entries (`SYS_TABLE`
   always, `SYS_CATALOG` when the catalog changed),
2. fsyncs them (`flush` — fsync #1),
3. logs the superseded pages (spilling retired-log pages when the slot's share is full),
   persists the free-list page chain, then writes the **fixed-size** metadata record
   (root, `version`, `next_page_id`, `next_table_id`, `freelist_head`, `freelist_crc`, the
   four `retired_*` fields) and the retired log's newest entries into the *alternate* meta
   slot and fsyncs again (`save_state` — fsync #2, the durable commit point); the chain
   pages ride this fsync,
4. flips the active-slot pointer, and only then moves the store's `durable_version` to the
   version saved.

Copy-on-write alone does not keep the durable slot's pages intact: a statement can publish
several versions before its `save_state` (a DDL statement's eager wrapper batch, the
commit batch, the catalog batch), and a page a later version superseded is still one the
durable slot reaches. So `CowBtree::try_gc` frees no page whose `freed_version` is at or
past `PageStore::durable_version()` — pinned until a newer slot's fsync returns, a failed
`save_state` included. The free-list chain is checksum-linked from the slot: `freelist_crc`
is the head page's checksum, and each chain body carries its successor's
(`[next_page][next_crc][count][ids]`), so a chain page a power cut did not land ends the
open-time walk instead of handing out another commit's ids. Superseded pages still in
`pending_gc` are handed to the save by the tree, their one owner (`CowBtree::save_state` →
`PageStore::save_state`'s `superseded`), and logged apart from the free list: the slot
carries the log's newest entries (at most 240) after its metadata, and past that a save
spills them into retired-log chain pages (`[next_page][next_crc][next_max][count][(id,
freed_version)…]`), written once and released once both slots' floors pass them. A reopen
takes every logged entry at or past the slot's floor as free, so a close or a kill does
not leak them, and a held snapshot does not make each commit rewrite them. What a write
the device refuses does to the store is `docs/storage.md` § Crash Recovery.

Every data page is likewise CRC32-checksummed — stamped on `put` (over the page buffer,
into the header's `checksum` field) and verified on `get`, so a torn or bit-rotted page
fails loud (`PageStoreError::Corruption`, distinct from a missing page).
