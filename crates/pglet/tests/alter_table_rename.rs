//! `ALTER TABLE … RENAME TO` on a file-backed `Database`: the store's directory follows
//! the catalog across a reopen, as do an index's and a constraint's new names, and a
//! block's rename taken back — whole or to a savepoint — leaves the directory, the
//! tree's entry and the catalog as they were, so a reopen finds the table under its old
//! name with its rows and indexes. Also the command tags, which the differential
//! fixtures do not compare.

#![expect(
    clippy::unwrap_used,
    reason = "test setup `.unwrap()`s each statement so a failure surfaces where it happens"
)]

use crate::common;

use common::ScratchDir;
use pglet::Database;

/// `sql`'s last result's rows, each column's text joined by `|`.
fn rows(db: &mut Database, sql: &str) -> Vec<String> {
    let results = db.execute(sql).unwrap();
    results
        .last()
        .unwrap()
        .rows
        .iter()
        .map(|r| {
            r.iter()
                .map(|v| format!("{v:?}"))
                .collect::<Vec<_>>()
                .join("|")
        })
        .collect()
}

#[test]
fn a_renamed_table_keeps_its_rows_indexes_and_references_across_a_reopen() {
    let dir = ScratchDir::new("rename_reopen");
    {
        let mut db = Database::open(&dir.path).unwrap();
        db.execute("CREATE TABLE ra (id SERIAL PRIMARY KEY, v TEXT CHECK (ra.v <> 'x'))")
            .unwrap();
        db.execute("CREATE INDEX ra_v ON ra (v) WHERE ra.v > 'a'")
            .unwrap();
        db.execute("CREATE TABLE rb (a INT REFERENCES ra (id))")
            .unwrap();
        db.execute("INSERT INTO ra (v) VALUES ('b'), ('c')")
            .unwrap();
        db.execute("INSERT INTO rb VALUES (1)").unwrap();
        db.execute("ALTER TABLE ra RENAME TO rz").unwrap();
        // A block's rename taken back whole, and one taken back to a savepoint.
        db.execute("BEGIN").unwrap();
        db.execute("ALTER TABLE rb RENAME TO ry").unwrap();
        db.execute("INSERT INTO ry VALUES (2)").unwrap();
        db.execute("ROLLBACK").unwrap();
        db.execute("BEGIN").unwrap();
        db.execute("ALTER TABLE rz RENAME TO ra2").unwrap();
        db.execute("SAVEPOINT s").unwrap();
        db.execute("ALTER TABLE ra2 RENAME TO ra3").unwrap();
        db.execute("ROLLBACK TO SAVEPOINT s").unwrap();
        db.execute("INSERT INTO ra2 (v) VALUES ('d')").unwrap();
        db.execute("COMMIT").unwrap();
    }
    let mut db = Database::open(&dir.path).unwrap();
    assert_eq!(
        rows(&mut db, "SELECT id, v FROM ra2 ORDER BY id"),
        [
            "Int4(1)|Text(\"b\")",
            "Int4(2)|Text(\"c\")",
            "Int4(3)|Text(\"d\")"
        ]
    );
    assert_eq!(rows(&mut db, "SELECT a FROM rb"), ["Int4(1)"]);
    for gone in ["ra", "rz", "ra3", "ry"] {
        let err = db.execute(&format!("SELECT * FROM {gone}")).unwrap_err();
        assert_eq!(err.sqlstate(), "42P01", "{gone}");
    }
    assert_eq!(
        db.execute("INSERT INTO rb VALUES (9)")
            .unwrap_err()
            .sqlstate(),
        "23503",
        "the foreign key references the renamed table"
    );
    assert_eq!(
        db.execute("INSERT INTO ra2 (v) VALUES ('x')")
            .unwrap_err()
            .sqlstate(),
        "23514"
    );
    assert_eq!(
        db.execute("INSERT INTO ra2 (id, v) VALUES (1, 'q')")
            .unwrap_err()
            .sqlstate(),
        "23505",
        "the primary key's index follows the table"
    );
    assert_eq!(
        rows(&mut db, "SELECT v FROM ra2 WHERE v > 'b' ORDER BY v"),
        ["Text(\"c\")", "Text(\"d\")"]
    );
    db.execute("INSERT INTO ra2 (v) VALUES ('e')").unwrap();
    assert_eq!(
        rows(&mut db, "SELECT pg_get_serial_sequence('ra2', 'id')"),
        ["Text(\"public.ra_id_seq\")"]
    );
}

/// `ALTER TABLE … RENAME COLUMN` follows every stored reference to the column — a unique
/// expression index, a partial index's predicate, a `CHECK`, a composite foreign key's
/// referenced columns — live, across a reopen (which re-derives the storage indexes from
/// the catalog), and back again with a block's rollback, where the storage indexes kept
/// the names they were built with.
#[test]
fn a_renamed_column_is_followed_by_its_indexes_checks_and_references_across_a_reopen() {
    let dir = ScratchDir::new("rename_column_reopen");
    {
        let mut db = Database::open(&dir.path).unwrap();
        db.execute(
            "CREATE TABLE cp (id INT PRIMARY KEY, v TEXT, n INT CHECK (cp.n > 0), UNIQUE (id, n))",
        )
        .unwrap();
        db.execute("CREATE UNIQUE INDEX cp_lower ON cp (lower(v)) WHERE n > 1")
            .unwrap();
        db.execute("CREATE TABLE cc (a INT, b INT, FOREIGN KEY (a, b) REFERENCES cp (id, n))")
            .unwrap();
        db.execute("INSERT INTO cp VALUES (1, 'A', 5), (2, 'b', 1)")
            .unwrap();
        db.execute("ALTER TABLE cp RENAME COLUMN n TO num").unwrap();
        db.execute("ALTER TABLE cp RENAME v TO word").unwrap();
        assert_eq!(
            db.execute("INSERT INTO cp VALUES (3, 'a', 4)")
                .unwrap_err()
                .sqlstate(),
            "23505",
            "the expression index over the renamed column still holds"
        );
        db.execute("INSERT INTO cp VALUES (4, 'B', 1)").unwrap();
        db.execute("BEGIN").unwrap();
        db.execute("ALTER TABLE cp RENAME COLUMN num TO z").unwrap();
        db.execute("INSERT INTO cp VALUES (5, 'c', 7)").unwrap();
        db.execute("ROLLBACK").unwrap();
    }
    let mut db = Database::open(&dir.path).unwrap();
    assert_eq!(
        rows(&mut db, "SELECT id, word, num FROM cp ORDER BY id"),
        [
            "Int4(1)|Text(\"A\")|Int4(5)",
            "Int4(2)|Text(\"b\")|Int4(1)",
            "Int4(4)|Text(\"B\")|Int4(1)"
        ]
    );
    for (sql, state) in [
        ("SELECT z FROM cp", "42703"),
        ("SELECT n FROM cp", "42703"),
        ("INSERT INTO cp VALUES (6, 'a', 9)", "23505"),
        ("INSERT INTO cp VALUES (6, 'q', 0)", "23514"),
        ("INSERT INTO cc VALUES (1, 4)", "23503"),
    ] {
        assert_eq!(db.execute(sql).unwrap_err().sqlstate(), state, "{sql}");
    }
    db.execute("INSERT INTO cc VALUES (1, 5)").unwrap();
    db.execute("INSERT INTO cp VALUES (6, 'b', 1)").unwrap();
}

/// A block's rename taken back — whole, or to a savepoint — leaves the storage index defs
/// reading the table under its old name: an in-block range or GIN read scans that table,
/// not one created later under the name the rename gave it. The defs' table name is what
/// those reads scan by, so the rollback puts it back with the directory.
#[test]
fn a_rolled_back_rename_leaves_in_block_index_reads_on_the_table() {
    for (savepoint, setup, insert, query, want) in [
        (
            false,
            "CREATE TABLE t (a INT); CREATE INDEX t_a ON t (a)",
            "INSERT INTO t VALUES (1), (7), (9)",
            "SELECT a FROM t WHERE a > 5 ORDER BY a",
            vec!["Int4(7)", "Int4(9)"],
        ),
        (
            true,
            "CREATE TABLE t (a INT); CREATE INDEX t_a ON t (a)",
            "INSERT INTO t VALUES (1), (7), (9)",
            "SELECT a FROM t WHERE a > 5 ORDER BY a",
            vec!["Int4(7)", "Int4(9)"],
        ),
        (
            true,
            "CREATE TABLE t (a INT, j JSONB); CREATE INDEX t_j ON t USING gin (j)",
            "INSERT INTO t VALUES (1, '{\"a\":1}'), (2, '{\"b\":2}')",
            "SELECT a FROM t WHERE j @> '{\"a\":1}'",
            vec!["Int4(1)"],
        ),
    ] {
        let mut db = Database::with_btree();
        db.execute(setup).unwrap();
        db.execute(insert).unwrap();
        db.execute("BEGIN").unwrap();
        if savepoint {
            db.execute("SAVEPOINT s").unwrap();
            db.execute("ALTER TABLE t RENAME TO u").unwrap();
            db.execute("ROLLBACK TO SAVEPOINT s").unwrap();
            db.execute("COMMIT").unwrap();
        } else {
            db.execute("ALTER TABLE t RENAME TO u").unwrap();
            db.execute("ROLLBACK").unwrap();
        }
        db.execute(&setup.replace(" t ", " u ").replace("t_", "u_"))
            .unwrap();
        db.execute(
            &insert
                .replace(" t ", " u ")
                .replace("(1", "(100")
                .replace("(2", "(200"),
        )
        .unwrap();
        db.execute("BEGIN").unwrap();
        assert_eq!(rows(&mut db, query), want, "{query}, savepoint {savepoint}");
        db.execute("ROLLBACK").unwrap();
    }
}

/// `ALTER INDEX … RENAME TO` and `ALTER TABLE … RENAME CONSTRAINT` are catalog writes:
/// the new names survive a reopen and still enforce under them (the store's index is
/// keyed by its OID, which the rename keeps), and a block's renames taken back leave
/// the old names behind.
#[test]
fn renamed_indexes_and_constraints_keep_their_names_and_enforce_across_a_reopen() {
    let dir = ScratchDir::new("rename_index_reopen");
    {
        let mut db = Database::open(&dir.path).unwrap();
        db.execute("CREATE TABLE ka (id INT PRIMARY KEY, v TEXT UNIQUE, n INT CHECK (n > 0))")
            .unwrap();
        db.execute("CREATE INDEX ka_n ON ka (n)").unwrap();
        db.execute("CREATE TABLE kb (a INT REFERENCES ka (id))")
            .unwrap();
        db.execute("INSERT INTO ka VALUES (1, 'a', 1)").unwrap();
        db.execute("ALTER INDEX ka_n RENAME TO ka_by_n").unwrap();
        db.execute("ALTER INDEX ka_v_key RENAME TO ka_v_unique")
            .unwrap();
        db.execute("ALTER TABLE ka RENAME CONSTRAINT ka_pkey TO ka_key")
            .unwrap();
        db.execute("ALTER TABLE ka RENAME CONSTRAINT ka_n_check TO ka_positive")
            .unwrap();
        db.execute("ALTER TABLE kb RENAME CONSTRAINT kb_a_fkey TO kb_parent")
            .unwrap();
        db.execute("BEGIN").unwrap();
        db.execute("ALTER INDEX ka_by_n RENAME TO ka_gone").unwrap();
        db.execute("ALTER TABLE ka RENAME CONSTRAINT ka_positive TO ka_gone2")
            .unwrap();
        db.execute("ROLLBACK").unwrap();
    }
    let mut db = Database::open(&dir.path).unwrap();
    assert_eq!(
        rows(
            &mut db,
            "SELECT indexname FROM pg_indexes WHERE tablename = 'ka' ORDER BY 1"
        ),
        [
            "Text(\"ka_by_n\")",
            "Text(\"ka_key\")",
            "Text(\"ka_v_unique\")"
        ]
    );
    assert_eq!(
        rows(
            &mut db,
            "SELECT c.conname FROM pg_constraint c JOIN pg_class t ON t.oid = c.conrelid \
             WHERE t.relname IN ('ka', 'kb') AND c.contype <> 'n' ORDER BY 1"
        ),
        [
            "Text(\"ka_key\")",
            "Text(\"ka_positive\")",
            "Text(\"ka_v_unique\")",
            "Text(\"kb_parent\")"
        ]
    );
    for (sql, code, name) in [
        ("INSERT INTO ka VALUES (1, 'b', 1)", "23505", "ka_key"),
        ("INSERT INTO ka VALUES (2, 'a', 1)", "23505", "ka_v_unique"),
        ("INSERT INTO ka VALUES (3, 'c', 0)", "23514", "ka_positive"),
        ("INSERT INTO kb VALUES (9)", "23503", "kb_parent"),
    ] {
        let err = db.execute(sql).unwrap_err();
        assert_eq!(err.sqlstate(), code, "{sql}: {err}");
        assert!(err.to_string().contains(name), "{sql}: {err}");
    }
    assert_eq!(rows(&mut db, "SELECT id FROM ka WHERE n = 1"), ["Int4(1)"]);
}

/// A relation rename is tagged by the statement written, not the relation renamed, as
/// on 18.7: `ALTER INDEX` over a table and `ALTER TABLE` over an index each rename it
/// under their own tag. `RENAME CONSTRAINT` is `ALTER TABLE`.
#[test]
fn a_rename_takes_the_written_statement_s_tag() {
    let mut db = Database::with_btree();
    db.execute("CREATE TABLE tg (id INT PRIMARY KEY, n INT)")
        .unwrap();
    db.execute("CREATE INDEX tg_n ON tg (n)").unwrap();
    for (sql, tag) in [
        ("ALTER INDEX tg_n RENAME TO tg_n2", "ALTER INDEX"),
        ("ALTER TABLE tg_n2 RENAME TO tg_n3", "ALTER TABLE"),
        ("ALTER INDEX tg RENAME TO th", "ALTER INDEX"),
        (
            "ALTER TABLE th RENAME CONSTRAINT tg_pkey TO th_pkey",
            "ALTER TABLE",
        ),
    ] {
        let result = db.execute(sql).unwrap().remove(0);
        assert_eq!(result.command_tag, tag, "{sql}");
    }
    assert_eq!(
        rows(
            &mut db,
            "SELECT indexname FROM pg_indexes WHERE tablename = 'th' ORDER BY 1"
        ),
        ["Text(\"tg_n3\")", "Text(\"th_pkey\")"]
    );
}
