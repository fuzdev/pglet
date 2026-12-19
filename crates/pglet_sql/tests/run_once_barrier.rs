//! The run-once barrier: a sub-plan marked `Uncorrelated` that does read the enclosing
//! row raises `XX000` (`Error::Internal`) on its first run rather than answering one
//! row's value for every row. The planner never marks one so; these plant the mistake.

use crate::common;
use common::*;
use pglet_sql::executor::{EvalEnv, execute_with_storage};
use pglet_sql::parser::parse_single;
use pglet_sql::planner::{Correlation, Expr, Plan};

#[test]
fn a_misjudged_sub_plan_raises_rather_than_answers() {
    let mut db = TestDb::new();
    db.run("CREATE TABLE o (k INT)");
    db.run("CREATE TABLE i (k INT, b INT)");
    db.run("INSERT INTO o VALUES (1), (2)");
    db.run("INSERT INTO i VALUES (1, 10), (2, 20)");
    for sql in [
        "SELECT (SELECT i.b FROM i WHERE i.k = o.k) FROM o",
        "SELECT EXISTS (SELECT 1 FROM i WHERE i.k = o.k) FROM o",
        "SELECT o.k IN (SELECT i.k FROM i WHERE i.b = o.k * 10) FROM o",
    ] {
        let mut plan = parse_single(sql, &db.schema)
            .unwrap_or_else(|e| panic!("{sql}: {e}"))
            .expect("a statement");
        let Plan::Project { exprs, .. } = &mut plan else {
            panic!("{sql}: expected a projection, got {plan:?}");
        };
        let mut planted = 0;
        for expr in exprs.iter_mut() {
            if let Expr::Subquery { correlation, .. }
            | Expr::Exists { correlation, .. }
            | Expr::InSubquery { correlation, .. } = expr
            {
                assert!(
                    correlation.get() == Correlation::Unproven,
                    "{sql}: the planner proved a correlated sub-plan"
                );
                correlation.set(Correlation::Uncorrelated);
                planted += 1;
            }
        }
        assert_eq!(
            planted, 1,
            "{sql}: expected one sub-plan in the select list"
        );
        let err = execute_with_storage(
            &plan,
            &mut db.schema,
            &mut db.storage,
            EvalEnv::default(),
            &mut db.sequence_session,
        )
        .expect_err(sql);
        assert_eq!(err.sqlstate(), "XX000", "{sql}: {err}");
    }
}
