//! A sub-plan the planner proves uncorrelated (`Correlation::Uncorrelated`) runs once per
//! statement, on first use, as Postgres runs a parameter-free initPlan; every other one
//! runs per row.
//!
//! The differential fixtures (`select/sublink_once_*.sql`) hold the answers against
//! Postgres. These hold the planner's verdicts, which no answer shows for a sub-plan
//! that reads nothing volatile, and the memo's lifetime: one statement, never a
//! cached plan's next execution.

#![expect(
    clippy::unwrap_used,
    reason = "setup and result reads `.unwrap()`, so a failed one surfaces where it happens"
)]

use pglet::Database;
use pglet_sql::planner::{Correlation, Expr, Plan};
use pglet_sql::types::Value;

fn database() -> Database {
    let mut db = Database::in_memory();
    db.execute(
        "CREATE TABLE o (a INT, k INT);
         CREATE TABLE i (b INT, k INT);
         INSERT INTO o VALUES (1, 1), (2, 2), (3, 3), (4, 4);
         INSERT INTO i VALUES (10, 1), (20, 2);",
    )
    .unwrap();
    db
}

/// How many of `sql`'s sub-plans, at any depth, the planner proved uncorrelated, and how
/// many it left per row.
fn verdicts(db: &Database, sql: &str) -> (usize, usize) {
    let plans = pglet_sql::parser::parse(sql, db.schema()).unwrap();
    let (mut once, mut per_row) = (0, 0);
    for plan in &plans {
        pglet_sql::depth::for_each_node(plan, &mut |_: &Plan| {}, &mut |expr| {
            if let Expr::Subquery { correlation, .. }
            | Expr::Exists { correlation, .. }
            | Expr::InSubquery { correlation, .. } = expr
            {
                match correlation {
                    Correlation::Uncorrelated => once += 1,
                    Correlation::Unproven => per_row += 1,
                }
            }
        });
    }
    (once, per_row)
}

/// The rows of `sql`'s last statement.
fn rows(db: &mut Database, sql: &str) -> Vec<Vec<Value>> {
    db.execute(sql).unwrap().pop().unwrap().rows
}

#[test]
fn the_planner_proves_what_reads_no_enclosing_row() {
    let db = database();
    for (sql, expected) in [
        // A reference to the sub-plan's own relation, a bare one, and none at all.
        ("SELECT (SELECT max(b) FROM i) FROM o", (1, 0)),
        ("SELECT (SELECT max(i.b) FROM i) FROM o", (1, 0)),
        ("SELECT (SELECT 1) FROM o", (1, 0)),
        // An enclosing reference, qualified and bare.
        (
            "SELECT (SELECT max(b) FROM i WHERE i.k = o.k) FROM o",
            (0, 1),
        ),
        ("SELECT (SELECT max(b) FROM i WHERE i.k = a) FROM o", (0, 1)),
        // An enclosing reference inside an aggregate's argument.
        ("SELECT (SELECT max(o.a) FROM i) FROM o", (0, 1)),
        // The three forms, in a WHERE.
        ("SELECT a FROM o WHERE k IN (SELECT k FROM i)", (1, 0)),
        (
            "SELECT a FROM o WHERE EXISTS (SELECT 1 FROM i WHERE i.k = 9)",
            (1, 0),
        ),
        (
            "SELECT a FROM o WHERE EXISTS (SELECT 1 FROM i WHERE i.k = o.k)",
            (0, 1),
        ),
        // An uncorrelated one inside a correlated one: once per statement, not per
        // evaluation of the one around it.
        (
            "SELECT (SELECT (SELECT max(b) FROM i) + o.a) FROM o",
            (1, 1),
        ),
        // A nested one reading only its parent's relation: correlated to its parent, and
        // the parent reads nothing outside itself.
        (
            "SELECT (SELECT (SELECT i.b + 0) FROM i WHERE i.k = 1) FROM o",
            (1, 1),
        ),
        // A nested one reading the outermost level makes both correlated.
        (
            "SELECT (SELECT (SELECT o.a) FROM i WHERE i.k = 1) FROM o",
            (0, 2),
        ),
        // A derived table inside the sub-plan is the sub-plan's.
        (
            "SELECT (SELECT max(d.b) FROM (SELECT b FROM i) d) FROM o",
            (1, 0),
        ),
        // Inside a LATERAL item: reading the join's left side is correlated, reading
        // nothing is not.
        (
            "SELECT z.v FROM o, LATERAL (SELECT (SELECT o.a) AS v) z",
            (0, 1),
        ),
        (
            "SELECT z.v FROM o, LATERAL (SELECT (SELECT 1) + o.a AS v) z",
            (1, 0),
        ),
        // A plain CTE is inlined, a derived table like any other; a materialized one read
        // inside a sub-plan is left per row (a recursive working table moves).
        (
            "WITH c AS (SELECT b FROM i) SELECT (SELECT max(b) FROM c) FROM o",
            (1, 0),
        ),
        (
            "WITH c AS (DELETE FROM i WHERE k = 9 RETURNING b) SELECT (SELECT max(b) FROM c) FROM o",
            (0, 1),
        ),
        (
            "WITH RECURSIVE r(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM r WHERE n < 3) \
             SELECT (SELECT max(n) FROM r) FROM o",
            (0, 1),
        ),
        // A parameter is no enclosing reference.
        ("SELECT (SELECT max(b) + $1 FROM i) FROM o", (1, 0)),
        // A write's clauses.
        ("DELETE FROM o WHERE k IN (SELECT k FROM i)", (1, 0)),
        (
            "DELETE FROM o WHERE EXISTS (SELECT 1 FROM i WHERE i.k = o.k)",
            (0, 1),
        ),
        ("UPDATE o SET a = (SELECT max(b) FROM i)", (1, 0)),
        (
            "UPDATE o SET a = (SELECT max(b) FROM i WHERE i.k = o.k)",
            (0, 1),
        ),
    ] {
        assert_eq!(verdicts(&db, sql), expected, "{sql}");
    }
}

#[test]
fn an_uncorrelated_sub_plan_runs_once_per_statement() {
    let mut db = database();
    // `random()` is volatile, so the distinct count says how many times it ran.
    let distinct = |db: &mut Database, sql: &str| rows(db, sql)[0][0].clone();
    assert_eq!(
        distinct(
            &mut db,
            "SELECT count(DISTINCT r) FROM (SELECT (SELECT random()) AS r FROM o) s"
        ),
        Value::Int8(1)
    );
    assert_eq!(
        distinct(
            &mut db,
            "SELECT count(DISTINCT r) FROM (SELECT (SELECT random() + o.a * 0) AS r FROM o) s"
        ),
        Value::Int8(4)
    );
    assert_eq!(
        distinct(
            &mut db,
            "SELECT count(DISTINCT r) FROM (SELECT (SELECT (SELECT random()) + o.a * 0) AS r FROM o) s"
        ),
        Value::Int8(1)
    );
}

/// The memo lives for one statement: a plan the cache holds runs its sub-plan again at
/// its next execution, over the rows as they are then.
#[test]
fn a_cached_plan_runs_its_sub_plan_again_at_each_execution() {
    let mut db = database();
    let sql = "SELECT (SELECT count(*) FROM i) FROM o LIMIT 1";
    assert_eq!(rows(&mut db, sql), vec![vec![Value::Int8(2)]]);
    db.execute("INSERT INTO i VALUES (30, 3)").unwrap();
    assert_eq!(rows(&mut db, sql), vec![vec![Value::Int8(3)]]);
}

/// A write's `WHERE` reads one answer of an uncorrelated sub-plan for every row, from
/// before the write, as Postgres's initPlan does.
#[test]
fn a_write_reads_its_sub_plans_answer_from_before_it() {
    let mut db = database();
    db.execute("UPDATE o SET a = a + (SELECT max(a) FROM o)")
        .unwrap();
    assert_eq!(
        rows(&mut db, "SELECT a FROM o ORDER BY k"),
        vec![
            vec![Value::Int4(5)],
            vec![Value::Int4(6)],
            vec![Value::Int4(7)],
            vec![Value::Int4(8)]
        ]
    );
    db.execute("DELETE FROM o WHERE a > (SELECT min(a) FROM o)")
        .unwrap();
    assert_eq!(rows(&mut db, "SELECT a FROM o"), vec![vec![Value::Int4(5)]]);
}
