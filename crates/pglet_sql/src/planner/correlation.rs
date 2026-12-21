//! Correlated-subquery resolution: re-resolving a nested query level's expressions
//! against the **enclosing** query's relations.
//!
//! # Why a second pass exists at all
//!
//! pglet's parser and planner are fused: `EXISTS (SELECT …)` is parsed *and fully
//! lowered* — its coercion pass run, its errors already propagated — from inside the
//! enclosing query's clause parsing, long before the enclosing query has a
//! [`ColumnScope`] of its own (`lower_select` builds it after the whole statement is
//! parsed). At the moment the inner scope is consumed, the outer scope does not exist.
//! Threading a parent pointer through the existing call order is therefore not a
//! matter of plumbing — there is nothing to point at.
//!
//! So the enclosing level fixes it up afterwards. Once `lower_select` has built its
//! scope, [`resolve_correlated_subplans`] walks the assembled plan, finds every
//! sub-plan embedded in an expression (`Expr::Subquery` / `Expr::Exists` /
//! `Expr::InSubquery` — leaves to every other walker), and **re-runs the coercion and
//! gate passes** over that sub-plan's expressions against a scope chained with the
//! enclosing levels ([`ColumnScope::nested_in`]). Descent recurses, so a two-level
//! nest is resolved with a three-level chain.
//!
//! Without this, a bare literal compared against an enclosing column
//! (`… WHERE EXISTS (SELECT 1 FROM b WHERE a.uid = '<uuid>')`) never got its coercing
//! cast, and the *eval-time* operand gate then saw `uuid = text` and raised `42883` on
//! a query Postgres runs.
//!
//! # Why re-running is safe rather than merely convenient
//!
//! The pass is **idempotent under a widening scope**. Every coercion rule is keyed on
//! an operand it can type: a comparison casts a string literal only beside a *typed*
//! column, and the `CASE`/`COALESCE`/`greatest` unifications **decline outright** when
//! any branch is a column the scope cannot type (`is_untyped_column`). So the first
//! run leaves a correlated reference's neighbourhood untouched rather than coercing it
//! against a wrong sibling, and the second run — with the reference now typed —
//! reaches the same decision Postgres does. Re-running with the *identical* scope
//! changes nothing, which is what lets the top level skip the rewrite entirely.
//!
//! # No expression is deferred into silence
//!
//! The rewrite is not a marker that something might revisit; it is
//! `resolve_expr_types_gated` run again, in full, including
//! `validate_const_casts` and the static comparison gate. A reference that resolves at
//! **no** level is left exactly as the first run left it — uncoerced — and the
//! eval-time operand gate raises on it as it always has. Widening the scope can only
//! turn a loud-at-eval error into a loud-at-plan one, or into the row Postgres
//! returns; it can never turn either into silence. The one direction that *could*
//! introduce silence — resolving a name against an enclosing relation when it really
//! belonged to an un-enumerable relation at the inner level — is closed by
//! registering such a relation **non-exhaustively**: a level holding a relation this
//! module cannot fully enumerate stops the walk instead of letting the name escape
//! outward.
//!
//! @module

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::Result;
use crate::catalog::Schema;

use super::coercion::{ColumnScope, OutputEntry, check_boolean_clause, resolve_expr_types_gated};
use super::dml::{
    insert_returning_relations, lowers_clauses, on_conflict_action_scope, returning_scope,
};
use super::expr::{BoolContext, Correlation, CorrelationFact, EarlyStop, Expr, TargetList};
use super::plan::{
    CtePlan, EnclosingColumns, InsertRows, OnConflictAction, Plan, scan_effective_name,
};
use super::query::{
    OuterTyping, SetOpColumns, SideScopes, collect_referenced_columns,
    key_may_name_an_output_column, unify_set_op_columns,
};
use crate::types::ColumnDesc;

/// Re-resolve every **nested** query level inside `plan` against the enclosing levels.
///
/// Called by `lower_select`, `lower_update`, and `lower_delete` once each has built
/// its own scope. `plan`'s own expressions are already resolved against exactly this
/// level's scope, so they are left alone; only the sub-plans embedded in them (and the
/// levels below those) are re-run.
///
/// `lower_insert` calls it too, and an `INSERT` is the one entry point whose clauses do
/// **not** share a namespace: `RETURNING` names the target, the `ON CONFLICT` action
/// names the target and `EXCLUDED`, and neither may reach an enclosing level. So
/// [`walk_level`]'s `Plan::Insert` arm builds a scope per clause rather than reading the
/// one `here` every other arm shares. Its `VALUES` cells and its `INSERT … SELECT` source
/// are deliberately not visited: a `VALUES` cell has no namespace in Postgres, and the
/// source is lowered as a statement in its own right and re-walked by its own
/// `lower_select`.
///
/// # Errors
///
/// A constant string cast the widened scope newly created and that cannot be coerced
/// (`22P02` / `22007` / …), or a comparison the widened scope newly typed and for
/// which Postgres has no operator (`42883`) — the same errors
/// [`resolve_expr_types_gated`] raises at any other clause position.
pub fn resolve_correlated_subplans(
    plan: &mut Plan,
    schema: &Schema,
    chain_is_complete: bool,
) -> Result<()> {
    // Nearly every statement has no sub-plan at all; the read-only pre-check keeps the
    // rewriting walk (which rebuilds expression trees) off that path entirely.
    if !contains_subplan(plan) {
        return Ok(());
    }
    let here = level_scope(plan, schema);
    walk_level(
        plan,
        &here,
        &ColumnScope::default(),
        schema,
        false,
        chain_is_complete,
    )
}

/// Resolve the `LATERAL` items on the right of the join `plan` against the relations
/// before them, as the parser builds the join — before the level holding it is lowered.
///
/// The statement's own re-walk resolves them again over the whole chain
/// ([`walk_lateral_side`]), which is what closes their binding gate. This earlier pass
/// is for the level's own lowering, which reads a lateral item's output columns: a
/// column computed from a left relation's (`LATERAL (SELECT p.id + 1 AS s) z`) has no
/// type until its reference is resolved, and the level's clauses over it — `z.s = 3`
/// inside an expression subquery, which no later pass re-types — would be typed
/// against the guess. The chain is never complete here, so nothing is refused that the
/// enclosing levels might still answer; re-running is idempotent, as for every level.
///
/// # Errors
///
/// What [`resolve_level`] raises over an incomplete chain.
pub fn resolve_lateral_join(plan: &mut Plan, schema: &Schema) -> Result<()> {
    if let Plan::Join { left, right, .. } = plan
        && right.has_lateral_item()
    {
        let lateral_outer = level_scope(left, schema);
        resolve_lateral_items(right, &lateral_outer, schema)?;
    }
    Ok(())
}

/// [`resolve_lateral_join`]'s walk of the right side: each lateral item resolved against
/// `lateral_outer`, one level added per join it sits right of, as
/// [`walk_lateral_side`] chains them.
fn resolve_lateral_items(
    plan: &mut Plan,
    lateral_outer: &ColumnScope,
    schema: &Schema,
) -> Result<()> {
    crate::depth::check_stack()?;
    match plan {
        Plan::SubqueryScan {
            subquery,
            lateral: true,
            ..
        } => {
            refuse_outer_level_aggregates(
                subquery,
                schema,
                "FROM clause of their own query level",
            )?;
            resolve_level(subquery, lateral_outer, schema, false)
        }
        Plan::Join { left, right, .. } => {
            resolve_lateral_items(left, lateral_outer, schema)?;
            if right.has_lateral_item() {
                let inner = level_scope(left, schema).nested_in(lateral_outer);
                resolve_lateral_items(right, &inner, schema)
            } else {
                Ok(())
            }
        }
        _ => Ok(()),
    }
}

/// Refuse an aggregate in a `LATERAL` subquery whose arguments hold column references
/// and none of them is the subquery's own — 18.7's `42803 aggregate functions are not
/// allowed in FROM clause of their own query level`.
///
/// 18.6 evaluates an aggregate at the level of the columns its arguments name
/// (`check_agg_arguments`), so one over only the items before the lateral subquery belongs
/// to the query whose `FROM` holds it, where an aggregate is not allowed. pglet has no
/// outer-level aggregates (`EDGES.md` row 303) and would evaluate it inside the subquery,
/// once per left row — an answer where 18.7 refuses. A reference the subquery's own level
/// may own (an uncertain one included) keeps the aggregate there, as 18.6 does when its
/// arguments mix levels.
///
/// A set operation's arms are each a query level of their own, each judged with its own
/// scope; the set operation's trailing `ORDER BY` / `LIMIT` over them names only its
/// output columns.
///
/// `context` is where 18.7 says the aggregate is not allowed: the clause of the level the
/// aggregate's columns name ([`refuse_write_level_aggregates`]).
fn refuse_outer_level_aggregates(
    subquery: &Plan,
    schema: &Schema,
    context: &'static str,
) -> Result<()> {
    refuse_enclosing_level_aggregates(subquery, schema, context, None)
}

/// [`refuse_outer_level_aggregates`] over `subquery`, and, for a write's clause
/// (`between` given), over every level nested in it too: an aggregate whose columns no
/// level from the clause's subquery down to its own may own names only the write's, and
/// 18.7 evaluates it at the write's level, where it is not allowed. `between` holds the
/// scopes of the levels between the write and `subquery`, outermost first.
fn refuse_enclosing_level_aggregates(
    subquery: &Plan,
    schema: &Schema,
    context: &'static str,
    between: Option<&mut Vec<ColumnScope>>,
) -> Result<()> {
    crate::depth::check_stack()?;
    match subquery {
        Plan::SetOp { left, right, .. } => {
            let mut between = between;
            refuse_enclosing_level_aggregates(left, schema, context, between.as_deref_mut())?;
            return refuse_enclosing_level_aggregates(right, schema, context, between);
        }
        Plan::Sort { input, .. } | Plan::Limit { input, .. }
            if matches!(set_op_beneath(input), Some(Plan::SetOp { .. })) =>
        {
            return refuse_enclosing_level_aggregates(input, schema, context, between);
        }
        _ => {}
    }
    let own = level_scope(subquery, schema);
    let mut aggregates = Vec::new();
    level_aggregates(subquery, &mut aggregates);
    for aggregate in aggregates {
        let mut columns = Vec::new();
        column_references(aggregate, &mut columns);
        let owned = |(q, n): &(Option<&str>, &str)| {
            own.may_own(*q, n)
                || between
                    .as_deref()
                    .is_some_and(|levels| levels.iter().any(|level| level.may_own(*q, n)))
        };
        if !columns.is_empty() && !columns.iter().any(owned) {
            return Err(crate::Error::AggregateNotAllowed { context });
        }
    }
    if let Some(between) = between {
        let mut nested = Vec::new();
        level_subplans(subquery, &mut nested);
        between.push(own);
        let judged = nested.into_iter().try_for_each(|plan| {
            refuse_enclosing_level_aggregates(plan, schema, context, Some(&mut *between))
        });
        between.pop();
        judged?;
    }
    Ok(())
}

/// The query levels nested in `plan`'s own level: the sub-plans its expressions hold,
/// and its `FROM` items' derived tables, not looking inside any of them.
fn level_subplans<'p>(plan: &'p Plan, out: &mut Vec<&'p Plan>) {
    let exprs = |list: &'p [Expr], out: &mut Vec<&'p Plan>| {
        for e in list {
            clause_subplans(e, out);
        }
    };
    match plan {
        Plan::LockRows { input, .. }
        | Plan::Distinct { input }
        | Plan::Limit { input, .. }
        | Plan::JunkFilter { input, .. } => level_subplans(input, out),
        Plan::Filter { input, predicate } => {
            clause_subplans(predicate, out);
            level_subplans(input, out);
        }
        Plan::Project {
            input, exprs: list, ..
        } => {
            exprs(list, out);
            level_subplans(input, out);
        }
        Plan::Sort {
            input, order_by, ..
        } => {
            for key in order_by {
                clause_subplans(&key.expr, out);
            }
            level_subplans(input, out);
        }
        Plan::DistinctOn { on_exprs, input } => {
            exprs(on_exprs, out);
            level_subplans(input, out);
        }
        Plan::Aggregate {
            input,
            group_by,
            exprs: list,
            having,
            ..
        } => {
            exprs(group_by, out);
            exprs(list, out);
            if let Some(having) = having {
                clause_subplans(having, out);
            }
            level_subplans(input, out);
        }
        Plan::Window {
            input,
            window_exprs,
            ..
        } => {
            exprs(window_exprs, out);
            level_subplans(input, out);
        }
        Plan::Join {
            left, right, on, ..
        } => {
            clause_subplans(on, out);
            level_subplans(left, out);
            level_subplans(right, out);
        }
        Plan::SubqueryScan { subquery, .. } => out.push(subquery),
        _ => {}
    }
}

/// Refuse an aggregate in a subquery of a write's clause whose arguments name columns,
/// none of them the subquery's own: 18.7's `42803`.
///
/// Its level is the write's, where 18.7 refuses it (`aggregate functions are not allowed in
/// WHERE`, `… in UPDATE` for a `SET` right-hand side, `… in RETURNING`). pglet has no
/// outer-level aggregates (`EDGES.md`
/// row 303) and evaluated it inside the subquery, once per target row — so `UPDATE t SET b
/// = 1 WHERE a = (SELECT max(t.a) FROM g)` updated every row. The clauses are judged in
/// the order 18.6 transforms them (`transformUpdateStmt`: `WHERE`, `RETURNING`, then the
/// `SET` list). Every level nested in a clause's subqueries is judged too, against the
/// levels between it and the write: `DELETE FROM t WHERE EXISTS (SELECT 1 FROM g WHERE
/// (SELECT max(t.a) FROM h) > 0)` deleted every row. A sub-plan inside a `WITH` is not
/// descended.
pub fn refuse_write_level_aggregates(plan: &Plan, schema: &Schema) -> Result<()> {
    let clauses: [(&'static str, Vec<&Expr>); 3] = match plan {
        Plan::Update {
            filter,
            returning,
            assignments,
            ..
        } => [
            ("WHERE", filter.iter().collect()),
            ("RETURNING", returning.iter().collect()),
            ("UPDATE", assignments.iter().map(|(_, e)| e).collect()),
        ],
        Plan::Delete {
            filter, returning, ..
        } => [
            ("WHERE", filter.iter().collect()),
            ("RETURNING", returning.iter().collect()),
            ("", Vec::new()),
        ],
        Plan::Insert { returning, .. } => [
            ("RETURNING", returning.iter().collect()),
            ("", Vec::new()),
            ("", Vec::new()),
        ],
        _ => return Ok(()),
    };
    for (context, exprs) in clauses {
        let mut subplans = Vec::new();
        for e in exprs {
            clause_subplans(e, &mut subplans);
        }
        for subplan in subplans {
            refuse_enclosing_level_aggregates(subplan, schema, context, Some(&mut Vec::new()))?;
        }
    }
    Ok(())
}

/// The sub-plans `expr` holds directly, not looking inside one.
fn clause_subplans<'e>(expr: &'e Expr, out: &mut Vec<&'e Plan>) {
    if let Expr::Subquery { plan, .. } | Expr::Exists { plan, .. } | Expr::InSubquery { plan, .. } =
        expr
    {
        out.push(plan);
    }
    expr.for_each_child(|child| clause_subplans(child, out));
}

/// The set operation under a set-operation query's trailing `ORDER BY` / `LIMIT`
/// wrappers, if `plan` is one.
fn set_op_beneath(plan: &Plan) -> Option<&Plan> {
    match plan {
        Plan::SetOp { .. } => Some(plan),
        Plan::Sort { input, .. } | Plan::Limit { input, .. } => set_op_beneath(input),
        _ => None,
    }
}

/// The aggregate calls a query level's own nodes hold — its projection, grouping,
/// `HAVING`, sort and window expressions — down to its `FROM` items, and none inside a
/// subquery, which is its own level.
fn level_aggregates<'p>(plan: &'p Plan, out: &mut Vec<&'p Expr>) {
    let exprs: Vec<&Expr> = match plan {
        Plan::Project { exprs, .. } => exprs.iter().collect(),
        Plan::Aggregate {
            group_by,
            exprs,
            having,
            ..
        } => group_by.iter().chain(exprs).chain(having).collect(),
        Plan::Sort { order_by, .. } => order_by.iter().map(|k| &k.expr).collect(),
        Plan::DistinctOn { on_exprs, .. } => on_exprs.iter().collect(),
        Plan::Window { window_exprs, .. } => window_exprs.iter().collect(),
        _ => Vec::new(),
    };
    for e in exprs {
        collect_aggregates(e, out);
    }
    match plan {
        Plan::LockRows { input, .. }
        | Plan::Filter { input, .. }
        | Plan::Project { input, .. }
        | Plan::Sort { input, .. }
        | Plan::Distinct { input }
        | Plan::DistinctOn { input, .. }
        | Plan::Limit { input, .. }
        | Plan::JunkFilter { input, .. }
        | Plan::Aggregate { input, .. }
        | Plan::Window { input, .. } => level_aggregates(input, out),
        _ => {}
    }
}

/// The `Expr::Aggregate` calls in `expr`, not looking inside a subquery.
fn collect_aggregates<'e>(expr: &'e Expr, out: &mut Vec<&'e Expr>) {
    if matches!(expr, Expr::Aggregate { .. }) {
        out.push(expr);
        return;
    }
    expr.for_each_child(|child| collect_aggregates(child, out));
}

/// The column references in `expr` as `(qualifier, name)`, not looking inside a subquery.
/// A qualified `t.*` is a reference to `t`'s row; a bare `*` (`count(*)`) names nothing.
fn column_references<'e>(expr: &'e Expr, out: &mut Vec<(Option<&'e str>, &'e str)>) {
    if let Expr::Column { table, name } = expr {
        if table.is_some() || name != "*" {
            out.push((table.as_deref(), name));
        }
        return;
    }
    expr.for_each_child(|child| column_references(child, out));
}

/// Judge the nested level `plan` against `enclosing`, the whole namespace around it, at
/// the position a statement's own level reaches it — so its verdict is raised in that
/// level's walk order rather than after every one of its clauses.
///
/// A copy is re-run, because the walk reaching it reads the plan and does not own it;
/// the statement's own [`resolve_correlated_subplans`] still rewrites the sub-plan in
/// place, and raises nothing this did not.
///
/// # Errors
///
/// What [`resolve_level`] raises over a complete chain.
pub(super) fn judge_nested_level(
    plan: &Plan,
    enclosing: &ColumnScope,
    schema: &Schema,
) -> Result<()> {
    let mut level = plan.clone();
    resolve_level(&mut level, enclosing, schema, true)
}

/// Re-resolve one nested level and everything below it.
///
/// `outer` is the chain of levels enclosing `plan` (already innermost-first). This
/// level's own relations are stamped level `0` in front of them, and every expression
/// this level owns is re-run against the result — unless `outer` names no relation at
/// all, in which case the chain adds nothing and the rewrite would be a no-op.
fn resolve_level(
    plan: &mut Plan,
    outer: &ColumnScope,
    schema: &Schema,
    chain_is_complete: bool,
) -> Result<()> {
    crate::depth::check_stack()?;
    // The chain is complete here — this level's own relations plus every enclosing
    // level's — which is what a nested level's scope was not at first lowering, so this
    // is where its binding gate can close. Before it did, the verdict was
    // row-count-dependent: `DELETE FROM t WHERE EXISTS (SELECT 1 FROM u WHERE u.k =
    // zzz.v)` over an **empty** `u` evaluated nothing and reported `DELETE 0` where 18.6
    // raises `42P01`, and an aggregate subquery's `HAVING bogusrel.c` deleted a row.
    let here = level_scope(plan, schema).nested_in(outer);
    // **Only a complete chain may close.** This pass runs at *every* level's own
    // lowering — `lower_select` calls it, and an inner `SELECT` is lowered before the
    // query containing it exists — so `outer` is the whole chain only when the plan this
    // walk started from is the statement's own top level. Closing regardless made a
    // two-level correlated reference `42P01`: at the middle query's own lowering the
    // outermost relation is simply not there yet.
    let here = if chain_is_complete {
        here.closed()
    } else {
        here
    };
    // **Always rewrite a nested level.** `rewrite` used to be `!outer.is_empty()`,
    // skipping the pass when the enclosing level contributed no relations — which is
    // precisely a level whose own scope is the whole chain and whose bogus qualifiers
    // therefore have nowhere left to hide. The pass is what runs the gate, so skipping
    // it skipped the gate.
    walk_level(plan, &here, outer, schema, true, chain_is_complete)
}

/// The scope a `Plan::Sort` / `Plan::DistinctOn` key re-resolves against: this level's
/// FROM relations, plus the **target-list entries** the sorted input carries.
///
/// **Three callers, and only the first re-resolves anything.** [`walk_level`] uses it for
/// a nested level's re-walk; `super::query::plan_no_from_distinct_on` and
/// `super::query::plan_no_from_order_limit` use it at a no-FROM select's *own* lowering —
/// for the `DISTINCT ON` keys and the trailing `ORDER BY` keys respectively — where the
/// FROM half is empty and the target list is therefore the whole namespace. Widening what
/// this offers is a change to all three, deliberately — the claimant set a bare key may
/// name is one rule, and a clause whose readers each hold their own copy of a rule is
/// how that rule drifts.
///
/// The second half is Postgres's `findTargetlistEntrySQL92` branch, spelled as a
/// claimant set rather than as a blanket exemption. `input` is the node the key reads
/// its row from, so its `output_columns` are exactly the names the key may answer from —
/// the select list, and the `pglet_junk_N` columns the planner minted for the keys the
/// select list could not answer. A name in neither that list nor the FROM relations
/// binds to nothing and is `42703`.
///
/// Each entry carries its **expression** beside its name ([`OutputEntry`]), because the
/// C loop's ambiguity test is `equal()` over two matching entries and not their count.
/// A junk column cannot add a claimant to a user's name for a reason worth checking
/// rather than assuming — Postgres skips `resjunk` entries here, while pglet keeps them
/// and relies on `super::query`'s minter reserving `pglet_junk_N` against the clause's
/// own output names, so no junk entry ever shares a name with a real one. The mirror
/// residual a previous reading of this claimed — that `ORDER BY pglet_junk_0` resolves
/// here and is `42703` there — does **not** reproduce: re-probed at both positions
/// (nested inside an `EXISTS`, and at top level) over all four minters (the aggregate,
/// window, `DISTINCT ON` and plain-sort ones), every nested one of those eight
/// **refuses** on both engines, and the top-level one succeeds only over an **empty** relation, where the
/// literal `totally_bogus` in the same position succeeds identically. One nested spelling
/// refuses with a *different* SQLSTATE, and it is not the junk name's doing:
/// `EXISTS (SELECT DISTINCT ON (c) c FROM jk ORDER BY pglet_junk_0)` is `42703` on 18.6
/// and `42P10 SELECT DISTINCT ON expressions must match initial ORDER BY expressions`
/// here — the same `42P10` at top level. What identifies it is that an ordinary bogus
/// name in that position answers identically (`… ORDER BY totally_bogus` is `42P10` here
/// too, at either row count), so what answers is the `DISTINCT ON`/`ORDER BY` prefix
/// check running ahead of name resolution, and nothing about `pglet_junk_N` is involved.
/// So nothing is left there: a level's own lowering carries the same claimant set now
/// ([`target_list_entries`]), and the junk name is not a member of anything of its own.
///
/// **Which keys may ride it is the key's own shape, and the caller decides that** —
/// [`key_may_name_an_output_column`], the same predicate `resolve_sort_key` uses at the
/// first lowering, never a second copy of it. `findTargetlistEntrySQL92` is entered only
/// for a key that *is* a one-field `ColumnRef`, so a qualifier (`t.lbl`) and any nesting
/// (`lbl+0`, `-lbl`, `lower(lbl)`) alike take the key out of the rule and leave every
/// name inside it an ordinary column reference gated against the FROM relations. Pushing
/// these names for the whole key tree instead was an over-acceptance measured on 18.6:
/// over `tt(q, a, b)`, `SELECT (SELECT q*10 AS z FROM tt ORDER BY z+0 LIMIT 1)` answered
/// `10` and `SELECT (SELECT count(*) AS c FROM tt GROUP BY a ORDER BY c+0 LIMIT 1)`
/// answered `1`, both `42703` there — while the *top-level* spelling of the first,
/// judged by `resolve_sort_key`, was already `42703` here. That pair is the
/// discriminator: the same key shape, judged correctly at one phase and wrongly at the
/// other.
pub(super) fn key_scope(here: &ColumnScope, input: &Plan, schema: &Schema) -> ColumnScope {
    let mut scope = here.clone();
    scope.push_output_entries(output_entries(here, input, schema));
    scope
}

/// The sorted input's output columns as [`OutputEntry`]s — name plus, where the input
/// **is** a target list, the entry's expression in the shape `equal()` compares.
///
/// The name half is `input.output_columns`, unchanged. The expression half comes from
/// [`target_list_exprs`] and is offered only when it lines up one-for-one with those
/// columns: a sole bare `*` is one projection expression standing for N output columns,
/// so zipping them would pair a name with the wrong entry. Where they do not line up
/// every identity is `None`, which is the pre-existing count-by-name behaviour.
fn output_entries(here: &ColumnScope, input: &Plan, schema: &Schema) -> Vec<OutputEntry> {
    let columns = input.output_columns(schema);
    let exprs = target_list_exprs(input)
        .filter(|exprs| exprs.len() == columns.len() && !exprs.iter().any(Expr::is_bare_star));
    columns
        .into_iter()
        .enumerate()
        .map(|(i, column)| OutputEntry {
            name: column.name,
            expr: exprs.map(|exprs| entry_identity(&exprs[i], here)),
        })
        .collect()
}

/// A target list's entries, for the caller that **has** the list rather than the plan
/// node carrying it — `super::query::lower_select_level`, which resolves its `ORDER BY` /
/// `DISTINCT ON` keys against its own select list once the wildcards are expanded.
///
/// The sibling of [`output_entries`] and deliberately not a second rule: both call the
/// same [`entry_identity`], so the `AS`-label strip and the bare-column binding decide
/// ambiguity identically at a level's own lowering and at the correlated re-walk. What
/// differs is only where the pair comes from — here the entry *is* the expression, so
/// every identity is `Some` and the name is [`Expr::output_name`] (which is what
/// `Plan::output_columns` names a projected entry too), where `output_entries` has to
/// line a plan's columns up against a target list that may not exist.
///
/// `targets` must be the **expanded** select list: a sole bare `*` is one expression
/// standing for N output columns, so the caller passes the star expansion instead.
pub(super) fn target_list_entries(targets: &[Expr], here: &ColumnScope) -> Vec<OutputEntry> {
    targets
        .iter()
        .map(|expr| OutputEntry {
            name: expr.output_name(),
            expr: Some(entry_identity(expr, here)),
        })
        .collect()
}

/// The expressions of `plan`'s target list, or `None` when `plan` emits a **range
/// table** row rather than a target list.
///
/// Three variants are matched: a `Project`, an `Aggregate` (a `GROUP BY` query's target
/// list — `SELECT c, c FROM ja2 WHERE false GROUP BY c ORDER BY c` reaches this arm and
/// no other), and a `ProjectUnnest`. Everything else answers `None` — the `Plan::Join` or
/// `Plan::Scan` a sort placed *below* the projection reads, whose same-named columns are
/// distinct columns Postgres would compare as distinct `Var`s.
///
/// `Plan::Values` is the one unmatched variant that arguably *is* a target list, and
/// **leaving it out is a measured false rejection** — not the free choice a previous
/// reading of this recorded. Neither half of that reading held. Its output names are not
/// always `column1`, `column2`, …: the FROM-clause spelling takes a user alias list, so
/// `FROM (VALUES (1,2)) v(a, a)` carries `a` twice (`42702` on both engines, measured).
/// And it is not out of reach either: a no-FROM `SELECT` lowers straight to
/// `Plan::Values` (`parser::select`'s `plan_select_no_from`), and `plan_no_from_distinct_on`
/// wraps that in `Plan::Sort` under a `Plan::DistinctOn` — so
/// `SELECT DISTINCT ON (q) 1 AS q, 1 AS q` reaches this walk with `Values` as the peeled
/// node, every identity is `None`, and the two entries count as two claimants: `42702`
/// here against 18.6's row (measured). Its **top-level** spelling reaches the same
/// derivation now, through `plan_no_from_distinct_on`'s own binding gate rather than this
/// walk, and answers the identical `42702` the eval-time resolver used to raise — so the
/// false rejection is one member at both positions rather than two. **A `Plan::Values` arm
/// would not retire the shape, though, because a second cause carries it**: over a
/// projection that lowers to `Plan::ProjectUnnest` this walk *does* answer, both entries
/// carry the identity `1`, and the plan-time gate correctly accepts — yet
/// `SELECT DISTINCT ON (q) unnest(ARRAY[1,2]) AS z, 1 AS q, 1 AS q` is still `42702` here
/// against 18.6's row, now from the **eval-time** resolver, whose claimant count is
/// by name. The empty-array spelling of that statement is `(0 rows)` on both engines
/// (measured), which is what puts the refusal at eval rather than at the gate.
/// The *`ORDER BY`* spelling of the same shape used to be out of it, and the reason was a
/// second gap rather than a defence: a no-FROM `SELECT` consumed and **discarded** the
/// trailing `ORDER BY` and `LIMIT`/`OFFSET` it parsed, so no key survived for any gate to
/// judge. That tail routes through `super::query::plan_no_from_order_limit` now, which
/// binds its keys against this same claimant set — so `SELECT 1 AS q, 1 AS q ORDER BY q`
/// is `42702` here against 18.6's row, joining the `DISTINCT ON` spelling as a **second
/// member** of this gap rather than an exemption from it. The control that identifies the
/// gap rather than the gate is `SELECT 1 AS q, 2 AS q ORDER BY q`, which is `42702` on
/// **both** engines — two entries 18.6 also calls ambiguous. A `Values` arm would
/// have to answer only for the no-FROM row, since a FROM-clause `(VALUES …)` sits under a
/// `Plan::SubqueryScan` this walk does not peel and whose columns *are* range-table
/// columns.
///
/// The column-preserving wrappers are peeled first, and that is load-bearing rather than
/// defensive: a `DISTINCT ON` reads its keys **above** the sort, so its input is
/// `Sort { Project { … } }` and stopping at the `Sort` reported every one of its target
/// list's entries as identity-less — `SELECT DISTINCT ON (c) c, c FROM ja2 WHERE false`
/// was `42702` against 18.6's `(0 rows)`. The set peeled is exactly
/// `Plan::output_columns_scoped`'s pass-through arm, so the peeled node's columns are
/// the ones the caller lined the entries up against. `Plan::JunkFilter` is **not** in
/// it — it is the one wrapper that drops columns, so peeling it would offer entries the
/// sorted row does not carry.
fn target_list_exprs(plan: &Plan) -> Option<&[Expr]> {
    match plan {
        Plan::Filter { input, .. }
        | Plan::Sort { input, .. }
        | Plan::Distinct { input, .. }
        | Plan::DistinctOn { input, .. }
        | Plan::Limit { input, .. } => target_list_exprs(input),
        Plan::Project { exprs, .. }
        | Plan::Aggregate { exprs, .. }
        | Plan::ProjectUnnest { exprs } => Some(exprs.as_slice()),
        _ => None,
    }
}

/// One target-list entry's identity, in the shape Postgres's `equal()` compares.
///
/// Two normalizations, each measured as a false rejection without it (both `(0 rows)` on
/// 18.6, both `42702` here before this):
///
/// - the `AS` label is **stripped**, because `resname` lives on the `TargetEntry` and not
///   on the expression — `SELECT c AS c, c FROM ja2 WHERE false ORDER BY c`;
/// - a **bare** column reference is bound to the relation carrying it, because a
///   transformed `Var` records the range-table entry and not the spelling —
///   `SELECT ja2.c, c FROM ja2 WHERE false ORDER BY c`, the shape a `SELECT *, c`
///   produces since wildcard expansion emits qualified references.
fn entry_identity(expr: &Expr, here: &ColumnScope) -> Expr {
    let expr = match expr {
        Expr::Alias { expr, .. } => expr.as_ref(),
        other => other,
    };
    bind_bare_columns(expr.clone(), here)
}

/// `expr` with every bare column reference qualified by the level-0 relation that
/// carries it, leaving one no single relation claims alone — see
/// [`ColumnScope::sole_relation_carrying`].
fn bind_bare_columns(mut expr: Expr, here: &ColumnScope) -> Expr {
    bind_bare_columns_in_place(&mut expr, here);
    expr
}

/// [`bind_bare_columns`] in place: the chain-forming variants are walked from this frame
/// rather than through a visitor's, so a chain costs one frame a level
/// (`crate::depth`).
fn bind_bare_columns_in_place(expr: &mut Expr, here: &ColumnScope) {
    match expr {
        Expr::Column { table, name } => {
            if table.is_none() {
                *table = here.sole_relation_carrying(name).map(ToString::to_string);
            }
        }
        Expr::BinaryOp { left, right, .. } | Expr::AnyAll { left, right, .. } => {
            bind_bare_columns_in_place(left, here);
            bind_bare_columns_in_place(right, here);
        }
        Expr::Negate(child)
        | Expr::UnaryPlus(child)
        | Expr::Not(child)
        | Expr::IsNull(child)
        | Expr::IsNotNull(child)
        | Expr::Cast { expr: child, .. }
        | Expr::CastTypmod { expr: child, .. }
        | Expr::InSubquery { expr: child, .. }
        | Expr::BooleanTest { expr: child, .. } => bind_bare_columns_in_place(child, here),
        Expr::InList {
            expr: child, list, ..
        } => {
            bind_bare_columns_in_place(child, here);
            bind_bare_columns_in_list(list, here);
        }
        other => other.for_each_child_mut(&mut |child| bind_bare_columns_in_place(child, here)),
    }
}

/// [`bind_bare_columns_in_place`] over an `IN` list's members.
#[inline(never)]
fn bind_bare_columns_in_list(list: &mut [Expr], here: &ColumnScope) {
    for item in list {
        bind_bare_columns_in_place(item, here);
    }
}

/// The scope one key of a `Plan::Sort` / `Plan::DistinctOn` resolves against — `keyscope`
/// when the key's shape reaches `findTargetlistEntrySQL92`, `here` otherwise.
///
/// The split between "this key may name an output column" and "this key's names are
/// ordinary FROM references" is one rule, and a second copy of it anywhere would be the
/// seam this module's own doc names — so every reader of that split calls this. They are
/// [`walk_level`]'s `Plan::Sort` and `Plan::DistinctOn` arms (a nested level's re-walk),
/// `super::query::resolve_sort_key` (a FROM-bearing level's own lowering, for both
/// clauses), `super::query::check_set_op_key_leaves` (a set-op's trailing `ORDER BY`,
/// applied per leaf one level down), and `super::query::plan_no_from_distinct_on` /
/// `super::query::plan_no_from_order_limit` (a no-FROM select's own lowering, where the
/// FROM half is empty). Read that as the readers there are, not as a count: a new clause
/// whose bare keys reach `findTargetlistEntrySQL92` belongs on this list rather than
/// beside it.
pub(super) const fn scope_for_key<'a>(
    key: &Expr,
    here: &'a ColumnScope,
    keyscope: &'a ColumnScope,
) -> &'a ColumnScope {
    if key_may_name_an_output_column(key) {
        keyscope
    } else {
        here
    }
}

/// Walk the nodes belonging to **one** query level, re-resolving each expression
/// against `here` (when `rewrite`) and handing every nested level the chained scope.
///
/// The match is exhaustive: a new `Plan` variant is a compile error here rather than a
/// silently unvisited node.
fn walk_level(
    plan: &mut Plan,
    here: &ColumnScope,
    outer: &ColumnScope,
    schema: &Schema,
    rewrite: bool,
    chain_is_complete: bool,
) -> Result<()> {
    crate::depth::check_stack()?;
    // The arms a nested level and a plan chain recurse through most are walked from
    // this frame; every other one in [`walk_level_rest`]'s (`crate::depth`). Each
    // keeps the order the arm states there.
    match plan {
        Plan::Filter { input, predicate } => {
            visit_level_clause(
                predicate,
                BoolContext::Where,
                here,
                schema,
                rewrite,
                chain_is_complete,
            )?;
            walk_level(input, here, outer, schema, rewrite, chain_is_complete)?;
            // A nested level is the only one with enclosing levels to key a probe from.
            #[cfg(feature = "index_acceleration")]
            if rewrite {
                lift_correlated_probe(plan, here, schema);
            }
            Ok(())
        }
        Plan::Project {
            input,
            exprs,
            enclosing,
            ..
        } => {
            for e in exprs.iter_mut() {
                visit_expr(e, here, schema, rewrite, chain_is_complete)?;
            }
            record_enclosing(exprs.iter(), here, enclosing, rewrite);
            walk_level(input, here, outer, schema, rewrite, chain_is_complete)
        }
        Plan::Distinct { input } | Plan::Limit { input, .. } | Plan::JunkFilter { input, .. } => {
            walk_level(input, here, outer, schema, rewrite, chain_is_complete)
        }
        Plan::Join {
            left, right, on, ..
        } => {
            visit_level_clause(
                on,
                BoolContext::JoinOn,
                here,
                schema,
                rewrite,
                chain_is_complete,
            )?;
            walk_level(left, here, outer, schema, rewrite, chain_is_complete)?;
            if right.has_lateral_item() {
                let lateral_outer = level_scope(left, schema).nested_in(outer);
                walk_lateral_side(
                    right,
                    here,
                    outer,
                    &lateral_outer,
                    schema,
                    rewrite,
                    chain_is_complete,
                )
            } else {
                walk_level(right, here, outer, schema, rewrite, chain_is_complete)
            }
        }
        _ => walk_level_rest(plan, here, outer, schema, rewrite, chain_is_complete),
    }
}

/// Turn a nested level's `Filter(Scan t)` into an index probe keyed by an enclosing
/// level's column, where a conjunct `t.col = <outer column>` has a single-column index
/// on `col` — `g.cell_id = c.id` inside `EXISTS (SELECT 1 FROM cell_grant g WHERE …)`,
/// which otherwise scans `t` once per enclosing row.
///
/// The level's own lowering could not take it: the sub-plan is lowered before the
/// enclosing query has a scope, so an outer reference was not yet provably outer
/// (`super::index_selection`'s `is_row_independent` declines every column). Here the
/// chained scope proves it ([`ColumnScope::enclosing_binding`]): a reference binds to an
/// enclosing level exactly when this level does not bind it, so the inner relation
/// never claims the name and the probe's key resolves through the same outer frame the
/// `Filter` read it from. The predicate is the one this walk just resolved, so the key
/// and residual carry its coercions. Only a level the first lowering left as
/// `Filter(Scan)` is taken: one that already probes keeps its probe.
///
/// What a probe changes is which rows reach the residual, the trade every index probe
/// makes (`docs/indexes.md` § The starved-leaf exception); inside a write the residual
/// must be unable to fail (`super::query`'s `probe_residual_admitted`).
#[cfg(feature = "index_acceleration")]
fn lift_correlated_probe(plan: &mut Plan, here: &ColumnScope, schema: &Schema) {
    let Plan::Filter { input, predicate } = plan else {
        return;
    };
    let Plan::Scan { table, alias } = input.as_ref() else {
        return;
    };
    let Some((index_oid, key_column, key_value, column_first, residual)) =
        super::index_selection::find_index_equality_correlated(
            predicate,
            table,
            alias.as_deref(),
            schema,
            |qualifier, name| here.enclosing_binding(qualifier, name).is_some(),
        )
    else {
        return;
    };
    let enclosing_comparison =
        |own: &Expr, enclosing: &Expr| here.comparison_with_enclosing_is_legal(own, enclosing);
    if !super::query::probe_residual_admitted(
        residual.as_ref(),
        table,
        alias.as_deref(),
        schema,
        &enclosing_comparison,
    ) {
        return;
    }
    let scan = Plan::IndexScan {
        table: table.clone(),
        alias: alias.clone(),
        index_oid,
        key_column,
        key_value: Box::new(key_value),
        column_first,
    };
    *plan = match residual {
        Some(rest) => Plan::Filter {
            input: Box::new(scan),
            predicate: rest,
        },
        None => scan,
    };
}

/// The right side of a join that holds a `LATERAL` item ([`Plan::has_lateral_item`]),
/// walked as [`walk_level`] walks it but for the lateral subqueries: each is resolved
/// against `lateral_outer` — the relations written before it in the `FROM`, chained in
/// front of the enclosing levels — where a plain derived table is resolved against
/// `outer` alone, which must not see a sibling item.
///
/// `lateral_outer` grows by one level per join the item sits right of, the left side's
/// relations stamped in front: the executor pushes one outer frame per such join, the
/// left row, so a reference resolves at the same level on both sides of the pipeline
/// (`executor::query`'s lateral join).
fn walk_lateral_side(
    plan: &mut Plan,
    here: &ColumnScope,
    outer: &ColumnScope,
    lateral_outer: &ColumnScope,
    schema: &Schema,
    rewrite: bool,
    chain_is_complete: bool,
) -> Result<()> {
    crate::depth::check_stack()?;
    match plan {
        Plan::SubqueryScan {
            subquery,
            lateral: true,
            ..
        } => resolve_level(subquery, lateral_outer, schema, chain_is_complete),
        Plan::Join {
            left, right, on, ..
        } => {
            visit_level_clause(
                on,
                BoolContext::JoinOn,
                here,
                schema,
                rewrite,
                chain_is_complete,
            )?;
            walk_lateral_side(
                left,
                here,
                outer,
                lateral_outer,
                schema,
                rewrite,
                chain_is_complete,
            )?;
            if right.has_lateral_item() {
                let inner = level_scope(left, schema).nested_in(lateral_outer);
                walk_lateral_side(
                    right,
                    here,
                    outer,
                    &inner,
                    schema,
                    rewrite,
                    chain_is_complete,
                )
            } else {
                walk_level(right, here, outer, schema, rewrite, chain_is_complete)
            }
        }
        _ => walk_level(plan, here, outer, schema, rewrite, chain_is_complete),
    }
}

/// A **clause root** of a nested level: its expression visited, then the boolean
/// context the clause puts it in gated — only when the pass rewrites, which is the same
/// condition the resolve rides (see [`walk_level_rest`]'s `visit_bool`).
fn visit_level_clause(
    expr: &mut Expr,
    ctx: BoolContext,
    here: &ColumnScope,
    schema: &Schema,
    rewrite: bool,
    chain_is_complete: bool,
) -> Result<()> {
    visit_expr(expr, here, schema, rewrite, chain_is_complete)?;
    if rewrite {
        check_boolean_clause(expr, ctx, here, schema)?;
    }
    Ok(())
}

/// [`walk_level`]'s arms other than the ones it walks itself.
#[inline(never)]
fn walk_level_rest(
    plan: &mut Plan,
    here: &ColumnScope,
    outer: &ColumnScope,
    schema: &Schema,
    rewrite: bool,
    chain_is_complete: bool,
) -> Result<()> {
    let visit =
        |e: &mut Expr| -> Result<()> { visit_expr(e, here, schema, rewrite, chain_is_complete) };
    // A **clause root** carries a boolean context the clause-agnostic `visit` cannot
    // see, so the three arms that own one say which they are. Without this every
    // nested level's `WHERE` / `HAVING` / `ON` is ungated against the chained scope —
    // the half that silently *writes*, since a correlated reference types to `None` at
    // the level's own lowering and only this re-walk can see it.
    let visit_bool = |e: &mut Expr, ctx: BoolContext| -> Result<()> {
        visit_expr(e, here, schema, rewrite, chain_is_complete)?;
        // Gated only when the pass rewrites, which is the same condition the resolve
        // rides: the statement's own top level was already gated at its lowering, and
        // `resolve_correlated_subplans` enters with `rewrite = false` for exactly that
        // reason.
        if rewrite {
            check_boolean_clause(e, ctx, here, schema)?;
        }
        Ok(())
    };
    match plan {
        Plan::LockRows { input, .. } => {
            walk_level(input, here, outer, schema, rewrite, chain_is_complete)
        }
        // Row-shaping nodes: their expressions belong to this level, and their input
        // stays at this level too.
        // Walked by `walk_level` itself: never here.
        Plan::Filter { .. }
        | Plan::Project { .. }
        | Plan::Distinct { .. }
        | Plan::Limit { .. }
        | Plan::JunkFilter { .. }
        | Plan::Join { .. } => walk_level(plan, here, outer, schema, rewrite, chain_is_complete),
        // `ORDER BY` and `DISTINCT ON` keys are the two clauses whose **bare** names may
        // name an output column rather than a FROM one (`findTargetlistEntrySQL92`), so
        // re-gating them against the FROM scope alone is a false rejection, and this walk
        // is where it was reachable: `SELECT (SELECT count(*) AS c FROM g GROUP BY k
        // ORDER BY c LIMIT 1)` was `42703` where 18.6 answers, since only a *nested*
        // level re-resolves its own expressions. Every junk column (`Plan::JunkFilter`)
        // is such a bare name too, so this is also what lets a key the output cannot
        // answer survive inside a subquery.
        //
        // The scope those names ride is `key_scope`: this level's FROM relations plus
        // the input's output columns as an **explicit claimant set**. The blanket
        // decline that stood here — and, until the keys moved below the projection, at a
        // level's own lowering too — judged
        // *no* bare name, so one binding to nothing survived plan time — and a statement
        // matching no row never reaches the eval-time resolver either, so it was never
        // judged at all: `DELETE FROM dt WHERE a NOT IN (SELECT a FROM du ORDER BY
        // bogus)` over an empty `du` removed **every** row where 18.6 is `42703`.
        Plan::Sort {
            input, order_by, ..
        } => {
            let keyscope = key_scope(here, input, schema);
            for key in order_by {
                let scope = scope_for_key(&key.expr, here, &keyscope);
                visit_expr(&mut key.expr, scope, schema, rewrite, chain_is_complete)?;
            }
            walk_level(input, here, outer, schema, rewrite, chain_is_complete)
        }
        Plan::DistinctOn { on_exprs, input } => {
            let keyscope = key_scope(here, input, schema);
            for e in on_exprs {
                let scope = scope_for_key(e, here, &keyscope);
                visit_expr(e, scope, schema, rewrite, chain_is_complete)?;
            }
            walk_level(input, here, outer, schema, rewrite, chain_is_complete)
        }
        Plan::Aggregate {
            input,
            group_by,
            exprs,
            having,
            enclosing,
            ..
        } => {
            for e in group_by.iter_mut().chain(exprs.iter_mut()) {
                visit(e)?;
            }
            if let Some(h) = having {
                visit_bool(h, BoolContext::Having)?;
            }
            record_enclosing(exprs.iter(), here, enclosing, rewrite);
            walk_level(input, here, outer, schema, rewrite, chain_is_complete)
        }
        Plan::Window {
            input,
            window_exprs,
            enclosing,
            ..
        } => {
            for e in window_exprs.iter_mut() {
                visit(e)?;
            }
            record_enclosing(window_exprs.iter(), here, enclosing, rewrite);
            walk_level(input, here, outer, schema, rewrite, chain_is_complete)
        }
        Plan::Values {
            rows, enclosing, ..
        } => {
            for row in rows.iter_mut() {
                for e in row {
                    visit(e)?;
                }
            }
            record_enclosing(rows.iter().flatten(), here, enclosing, rewrite);
            Ok(())
        }
        Plan::ProjectUnnest { exprs } => {
            for e in exprs {
                visit(e)?;
            }
            Ok(())
        }
        Plan::FunctionScan { args, .. } => {
            for e in args {
                visit(e)?;
            }
            Ok(())
        }
        // The accelerated read paths, visited **defensively — not load-bearing.**
        // Index selection has already destructured the comparison by the time these
        // nodes exist, so a visit here sees a lone probe value and never the column it
        // was compared against: it reaches neither the coercion (which casts a literal
        // only *beside* a typed column) nor the gate (which needs both operand types).
        // Making these three arms inert reddens nothing today.
        //
        // Two-profile parity holds for a different reason, and would hold without them.
        // An index probe's column is always a level-0 relation of the level being
        // resolved, so chaining the enclosing levels onto the scope cannot change the
        // type that column resolves to — the widened scope reaches the same verdict as
        // the narrow one. A probe value is row-independent (`is_row_independent`,
        // `index_selection.rs`) or a bare column [`lift_correlated_probe`] proved binds
        // to an enclosing level, which a re-visit leaves as it is: the outer level it
        // binds to is in every later, wider chain too. The arms stay because they cost
        // nothing and keep the walk total over the plan IR as these shapes grow.
        #[cfg(feature = "index_acceleration")]
        Plan::IndexScan { key_value, .. } => visit(key_value),
        #[cfg(feature = "index_acceleration")]
        Plan::IndexRangeScan { lower, upper, .. } => {
            for bound in lower.iter_mut().chain(upper.iter_mut()) {
                visit(&mut bound.value)?;
            }
            Ok(())
        }
        #[cfg(feature = "index_acceleration")]
        Plan::GinScan { probes, guards, .. } => {
            for e in probes.iter_mut().chain(guards.iter_mut()) {
                visit(e)?;
            }
            Ok(())
        }
        // A **FROM-clause** nested level chains from `outer`, not `here`: a derived
        // table, an inlined read-only CTE, a set-op arm, and a `WITH` CTE body all see
        // the *enclosing* query levels but **not** this level's own FROM relations.
        // That is Postgres's rule — without `LATERAL`, a FROM subquery referencing a
        // sibling relation is an error, not a binding — and passing `here` would hand
        // it a sibling's column type to cast against.
        Plan::SubqueryScan { subquery, .. } => {
            resolve_level(subquery, outer, schema, chain_is_complete)
        }
        // Each set-op arm is its own level, chained past the set-op node itself: the
        // node introduces no relation name, so it is not a namespace level at all.
        //
        // A column whose type waited on an enclosing level (`outer_pending`) is unified
        // here, once both arms are re-walked, against each arm's scope chained onto
        // `outer` — the namespace an arm's references resolve in — and the reference
        // types it was unified with are recorded for the statement's second parse
        // (`SetOpOuterTypes`).
        Plan::SetOp {
            op,
            left,
            right,
            column_types,
            outer_pending,
            outer_types,
            ..
        } => {
            resolve_level(left, outer, schema, chain_is_complete)?;
            resolve_level(right, outer, schema, chain_is_complete)?;
            if outer_pending.is_empty() {
                return Ok(());
            }
            let left_level = level_scope(left, schema);
            let left_chained = left_level.clone().nested_in(outer);
            let right_level = level_scope(right, schema);
            let right_chained = right_level.clone().nested_in(outer);
            let columns = std::mem::take(outer_pending);
            let unified = unify_set_op_columns(
                SetOpColumns {
                    op: *op,
                    left,
                    right,
                    column_types,
                    columns: &columns,
                },
                schema,
                &OuterTyping::Chained {
                    left: SideScopes {
                        level: &left_level,
                        chained: &left_chained,
                    },
                    right: SideScopes {
                        level: &right_level,
                        chained: &right_chained,
                    },
                    complete: chain_is_complete,
                },
            )?;
            if let Some(record) = outer_types {
                record.resolve(&unified.unified);
            }
            *outer_pending = unified.pending;
            Ok(())
        }
        // A `WITH`'s body *is* this statement's query level; each materialized CTE's
        // sub-plan (a data-modifying CTE's DML, a recursive CTE's two terms) is a
        // separate FROM-clause level.
        Plan::With { ctes, body } => {
            for plan in ctes.iter_mut().flat_map(CtePlan::plans_mut) {
                resolve_level(plan, outer, schema, chain_is_complete)?;
            }
            walk_level(body, here, outer, schema, rewrite, chain_is_complete)
        }
        // `UPDATE` / `DELETE` are query levels too: their target relation (plus an
        // `UPDATE … FROM` source) is exactly what a correlated `WHERE EXISTS (…)`
        // subquery must be able to see. Entered from `lower_update` / `lower_delete`.
        Plan::Update {
            from,
            assignments,
            filter,
            returning,
            ..
        } => {
            for (_, e) in assignments.iter_mut() {
                visit(e)?;
            }
            for e in filter.iter_mut().chain(returning.iter_mut()) {
                visit(e)?;
            }
            from.as_mut().map_or(Ok(()), |source| {
                walk_level(source, here, outer, schema, rewrite, chain_is_complete)
            })
        }
        Plan::Delete {
            filter, returning, ..
        } => {
            for e in filter.iter_mut().chain(returning.iter_mut()) {
                visit(e)?;
            }
            Ok(())
        }
        // An `INSERT` is two clauses with **two different namespaces**, so it is the one
        // arm that does not read `here`. `RETURNING` names the target relation
        // ([`insert_returning_relations`]); the `ON CONFLICT DO UPDATE` action names the
        // target and `EXCLUDED` ([`on_conflict_action_scope`]); and neither may reach an
        // enclosing level, so neither chains onto `outer` — a CTE's `INSERT` cannot see
        // the query containing it, and a top-level one has nothing to see. Both scopes
        // are the **same objects** the clauses' own lowering gated against, taken from
        // `super::dml` rather than rebuilt here.
        //
        // The clauses **not** visited are `VALUES` cells, the `INSERT … SELECT` source and
        // the `ON CONFLICT` **arbiter target**, and each for its own reason. The
        // `INSERT … SELECT` source is lowered as a statement in its own right and
        // re-walked by its own `lower_select` (`INSERT INTO it SELECT (SELECT b FROM et
        // ORDER BY zzz)` is `42703` on both engines, with and without this arm). A
        // `VALUES` cell is **loud for an unrelated structural reason**, and the
        // distinction matters: pglet cannot evaluate *any* subquery in a `VALUES` cell —
        // scalar, `EXISTS` and `IN` alike are `0A000 … requires execution context` — so
        // `INSERT INTO t9 VALUES ((SELECT b FROM e9 ORDER BY zzz))` is `0A000` here
        // against 18.6's `42703`, and its nested level is not *judged* so much as never
        // reached. (The derived-table spelling `VALUES ((SELECT q FROM (SELECT b AS q
        // FROM et ORDER BY zzz) x))` *is* `42703` on both, but only because
        // `Parser::in_from_item` resets `expr_subquery_depth` and the level's own scope
        // was therefore complete at its lowering — a property of the reset, not of this
        // clause.) So the day that `0A000` closes, the `VALUES` route becomes a
        // silent-wrong route with no guard, and this arm is where it would be closed.
        // The arbiter is never resolved or gated at all —
        // `lower_on_conflict` leaves it alone deliberately, since gating it would change
        // how an arbiter matches an expression index, and this arm keeps that posture.
        //
        // Until this arm existed those clauses' nested levels were judged by nobody: an
        // expression subquery encloses them, so each deferred its plan-time binding gate
        // at its own lowering, and `resolve_correlated_subplans` never ran over an
        // `INSERT` to close it. Over an empty inner relation the eval-time resolver never
        // fires either, so `INSERT INTO it VALUES (1) RETURNING (SELECT b FROM et ORDER
        // BY zzz)` wrote its row and the no-conflict `ON CONFLICT (id) DO UPDATE SET v =
        // (SELECT b FROM et ORDER BY zzz)` inserted, both `42703` on 18.6.
        //
        // **`rewrite` is ignored here**, unlike every other arm, and the real reason is
        // narrower than "only the descent is wanted". Passing the caller's `rewrite`
        // through is *indistinguishable* from hard-coding `false`: the only live entry to
        // this arm is `resolve_correlated_subplans`'s own `walk_level`, which passes
        // `false`, and an `assert!(!rewrite)` here never fires over the whole fixture
        // corpus or `cargo test --workspace`. Hard-coding `true` **is** distinguishable,
        // and on the statement that separates them it matches 18.6 where this does not:
        // over a `td(id PK, v INT, tx TEXT)`, the non-conflicting `… ON CONFLICT (id) DO
        // UPDATE SET v = 'abc', tx = (SELECT max(b)::text FROM ed)` is `22P02` there and
        // writes the row here. That is not a reason to flip it, because the divergence is
        // a **broader pre-existing class** — the same `SET v = 'abc'` with no subquery
        // anywhere writes silently too — so `true` would close only the sub-case that
        // happens to carry a sibling subquery, an arbitrary half-close. The class is tracked separately;
        // this arm stays on `false` so it closes none of it rather than
        // half of it.
        //
        // A target the catalog does not hold is skipped for [`lowers_clauses`]'s reason:
        // its columns are not derivable, and a closed scope over an empty relation would
        // answer `42703` in front of the executor's `42P01` for the table itself. **That
        // branch is unguarded**, and safely so: `lower_insert` tests the same predicate
        // before calling, and the only other route to this arm — a data-modifying CTE's
        // `INSERT` through `Plan::With`'s `resolve_level` — is not live, because
        // `wrap_with_ctes` builds the `Plan::With` *after* the body's own
        // `resolve_correlated_subplans` has run and nothing walks the assembled node.
        // Measured: with this branch mutated to `panic!`, the whole fixture corpus and
        // `cargo test --workspace` stay green. It stays because that route is written for
        // and would make the arm silently wrong the day it goes live.
        Plan::Insert {
            table,
            returning,
            on_conflict,
            ..
        } => {
            if !lowers_clauses(schema, table) {
                return Ok(());
            }
            // `ON CONFLICT` before `RETURNING`, which is `analyze.c`'s order for an
            // INSERT (row source, then `ON CONFLICT`, then `RETURNING`) and so decides
            // which clause reports when both are wrong. Measured on 18.6: over an empty
            // `eh`, `INSERT INTO th VALUES (3,3) ON CONFLICT (id) DO UPDATE SET v =
            // (SELECT b FROM eh ORDER BY aaa) RETURNING (SELECT b FROM eh ORDER BY bbb)`
            // is `42703 "aaa"`. Visiting `returning` first answers `"bbb"` — loud either
            // way, so no fixture that pins one clause alone can see it, which is why the
            // two-key fixture below exists.
            if let Some(OnConflictAction::DoUpdate {
                assignments,
                where_predicate,
            }) = on_conflict.as_mut().map(|c| &mut c.action)
            {
                let action_scope = on_conflict_action_scope(table, schema);
                for (_, e) in assignments.iter_mut() {
                    visit_expr(e, &action_scope, schema, false, chain_is_complete)?;
                }
                if let Some(predicate) = where_predicate {
                    visit_expr(predicate, &action_scope, schema, false, chain_is_complete)?;
                }
            }
            let clause_scope = returning_scope(&insert_returning_relations(table, schema));
            for e in returning.iter_mut() {
                visit_expr(e, &clause_scope, schema, false, chain_is_complete)?;
            }
            Ok(())
        }
        // Relation leaves and every non-query statement: no expression at this level
        // to re-resolve. A `DoBlock`'s statements are lowered as statements in their own
        // right rather than as nested *expression* levels, so they are not descended.
        Plan::Scan { .. }
        | Plan::VirtualScan { .. }
        | Plan::CteScan { .. }
        | Plan::Empty
        | Plan::Copy { .. }
        | Plan::CreateTable { .. }
        | Plan::DropTable { .. }
        | Plan::Truncate { .. }
        | Plan::CreateIndex { .. }
        | Plan::DropIndex { .. }
        | Plan::CreateType { .. }
        | Plan::DropType { .. }
        | Plan::DropSchema { .. }
        | Plan::CreateSchema { .. }
        | Plan::AlterTableAddColumn { .. }
        | Plan::AlterTableDropColumn { .. }
        | Plan::AlterTableDropConstraint { .. }
        | Plan::AlterTableAddCheck { .. }
        | Plan::AlterTableAddConstraint { .. }
        | Plan::AlterTableSetDefault { .. }
        | Plan::AlterTableSetNotNull { .. }
        | Plan::AlterTableDropNotNull { .. }
        | Plan::AlterTableRename { .. }
        | Plan::AlterTableRenameColumn { .. }
        | Plan::AlterTableRenameConstraint { .. }
        | Plan::AlterTableValidateConstraint { .. }
        | Plan::AlterTableAddIdentity { .. }
        | Plan::CreateSequence { .. }
        | Plan::AlterSequence { .. }
        | Plan::DropSequence { .. }
        | Plan::Noop { .. }
        | Plan::AlterTableUnperformed { .. }
        | Plan::Savepoint { .. }
        | Plan::RollbackToSavepoint { .. }
        | Plan::ReleaseSavepoint { .. }
        | Plan::BeginTransaction { .. }
        | Plan::CommitTransaction
        | Plan::RollbackTransaction
        | Plan::DoBlock { .. } => Ok(()),
    }
}

/// Record, on a projecting node of a nested level, the identity each of its target
/// list's references an enclosing level binds ([`EnclosingColumns`]) — under `here`,
/// the level chained onto the levels around it, which no scope had before this re-run.
///
/// Only a nested level's walk records (`rewrite`): the statement's own level binds every
/// reference it makes. A reference no level of `here` binds is left out, so a re-run
/// over an incomplete chain leaves it undecided rather than recording a guess.
fn record_enclosing<'e>(
    exprs: impl IntoIterator<Item = &'e Expr>,
    here: &ColumnScope,
    record: &EnclosingColumns,
    rewrite: bool,
) {
    if !rewrite {
        return;
    }
    let mut refs = Vec::new();
    for e in exprs {
        collect_referenced_columns(e, &mut refs);
    }
    let mut entries: Vec<(Option<String>, ColumnDesc)> = Vec::new();
    for (table, name) in refs {
        if entries.iter().any(|(q, c)| *q == table && c.name == name) {
            continue;
        }
        let Some((oid, enum_type)) = here
            .enclosing_binding(table.as_deref(), &name)
            .map(|bound| (bound.oid, bound.enum_type.name().map(ToString::to_string)))
        else {
            continue;
        };
        entries.push((
            table,
            ColumnDesc {
                enum_type,
                ..ColumnDesc::new(name, oid)
            },
        ));
    }
    record.record(entries);
}

/// Re-resolve `expr` against `here` (when `rewrite`), then hand every sub-plan it
/// embeds the chained scope.
fn visit_expr(
    expr: &mut Expr,
    here: &ColumnScope,
    schema: &Schema,
    rewrite: bool,
    chain_is_complete: bool,
) -> Result<()> {
    if rewrite {
        let taken = std::mem::replace(expr, Expr::Default);
        *expr = resolve_expr_types_gated(taken, here, schema)?;
    }
    judge_references(expr, here);
    descend_subplans(expr, here, schema, chain_is_complete)
}

/// Recurse through `expr` to every embedded sub-plan, resolving each as a nested
/// query level under `here`.
///
/// `Expr::Subquery` / `Expr::Exists` / `Expr::InSubquery` are leaves to
/// `Expr::for_each_child`, so the three are matched here explicitly; everything else
/// delegates its children to the shared walker.
/// [`descend_subplans`] over an `IN` list's members, in order.
#[inline(never)]
fn descend_subplans_in_list(
    list: &mut [Expr],
    here: &ColumnScope,
    schema: &Schema,
    chain_is_complete: bool,
) -> Result<()> {
    list.iter_mut()
        .try_for_each(|item| descend_subplans(item, here, schema, chain_is_complete))
}

fn descend_subplans(
    expr: &mut Expr,
    here: &ColumnScope,
    schema: &Schema,
    chain_is_complete: bool,
) -> Result<()> {
    crate::depth::check_stack()?;
    // The owned `map_children` rebuild below allocates, so skip it when there is
    // demonstrably nothing below to descend into.
    if !expr_contains_subplan(expr) {
        return Ok(());
    }
    match expr {
        Expr::Subquery { plan, correlation } => {
            resolve_subplan(plan, correlation, here, schema, chain_is_complete)
        }
        Expr::Exists {
            plan,
            correlation,
            early_stop,
            target_list,
            locking,
            ..
        } => {
            resolve_subplan(plan, correlation, here, schema, chain_is_complete)?;
            // The sub-plan's level chained in front of `here`, as its own walk chained it.
            let level = level_scope(plan, schema).nested_in(here);
            let decided = |expr: &Expr| super::coercion::exists_list_is_decided(expr, &level);
            let source = plan.exists_source(*locking, &decided);
            target_list.set(if source.is_some() {
                TargetList::Dropped
            } else {
                TargetList::Evaluated
            });
            early_stop.set(early_stop_verdict(
                source.map(|(node, _)| node),
                &level,
                schema,
            ));
            Ok(())
        }
        Expr::InSubquery {
            expr: subject,
            plan,
            correlation,
            ..
        } => {
            descend_subplans(subject, here, schema, chain_is_complete)?;
            resolve_subplan(plan, correlation, here, schema, chain_is_complete)
        }
        // The chain-forming variants are descended from this frame (`crate::depth`).
        Expr::BinaryOp { left, right, .. } | Expr::AnyAll { left, right, .. } => {
            descend_subplans(left, here, schema, chain_is_complete)?;
            descend_subplans(right, here, schema, chain_is_complete)
        }
        Expr::InList {
            expr: child, list, ..
        } => {
            descend_subplans(child, here, schema, chain_is_complete)?;
            descend_subplans_in_list(list, here, schema, chain_is_complete)
        }
        Expr::Negate(child)
        | Expr::UnaryPlus(child)
        | Expr::Not(child)
        | Expr::IsNull(child)
        | Expr::IsNotNull(child)
        | Expr::Cast { expr: child, .. }
        | Expr::CastTypmod { expr: child, .. }
        | Expr::BooleanTest { expr: child, .. } => {
            descend_subplans(child, here, schema, chain_is_complete)
        }
        other => {
            // Every child in place, in `map_children`'s order; the first error is
            // captured and returned, and no later child is descended.
            let mut error = None;
            other.for_each_child_mut(&mut |child| {
                if error.is_none()
                    && let Err(e) = descend_subplans(child, here, schema, chain_is_complete)
                {
                    error = Some(e);
                }
            });
            error.map_or(Ok(()), Err)
        }
    }
}

/// Whether `plan` embeds any sub-plan in an expression — the read-only pre-check that
/// keeps the rewriting walk (and the per-level scope construction, which allocates a
/// column map per relation) off the overwhelming majority of statements, which have no
/// subquery at all.
///
/// Exhaustive over `Plan` for the same reason [`walk_level`] is: a new query-shaped
/// variant must be a compile error, not a silently-skipped one. Unlike `walk_level`
/// this only has to find *whether* a sub-plan exists anywhere below, so nested levels
/// and same-level children are treated alike.
fn contains_subplan(plan: &Plan) -> bool {
    let any = |exprs: &[Expr]| exprs.iter().any(expr_contains_subplan);
    match plan {
        Plan::LockRows { input, .. } => contains_subplan(input),
        Plan::Filter { input, predicate } => {
            expr_contains_subplan(predicate) || contains_subplan(input)
        }
        Plan::Project { input, exprs, .. } => any(exprs) || contains_subplan(input),
        Plan::Sort {
            input, order_by, ..
        } => order_by.iter().any(|k| expr_contains_subplan(&k.expr)) || contains_subplan(input),
        Plan::DistinctOn { on_exprs, input } => any(on_exprs) || contains_subplan(input),
        Plan::Aggregate {
            input,
            group_by,
            exprs,
            having,
            ..
        } => {
            any(group_by)
                || any(exprs)
                || having.as_ref().is_some_and(expr_contains_subplan)
                || contains_subplan(input)
        }
        Plan::Window {
            input,
            window_exprs,
            ..
        } => any(window_exprs) || contains_subplan(input),
        Plan::Join {
            left, right, on, ..
        } => expr_contains_subplan(on) || contains_subplan(left) || contains_subplan(right),
        Plan::Distinct { input } | Plan::Limit { input, .. } | Plan::JunkFilter { input, .. } => {
            contains_subplan(input)
        }
        Plan::Values { rows, .. } => rows.iter().any(|row| any(row)),
        Plan::ProjectUnnest { exprs } => any(exprs),
        Plan::FunctionScan { args, .. } => any(args),
        #[cfg(feature = "index_acceleration")]
        Plan::IndexScan { key_value, .. } => expr_contains_subplan(key_value),
        #[cfg(feature = "index_acceleration")]
        Plan::IndexRangeScan { lower, upper, .. } => lower
            .iter()
            .chain(upper.iter())
            .any(|b| expr_contains_subplan(&b.value)),
        #[cfg(feature = "index_acceleration")]
        Plan::GinScan { probes, guards, .. } => any(probes) || any(guards),
        // A lateral item's references to the items before it are resolved only by the
        // re-walk, as an expression subquery's are, so it counts as a sub-plan.
        Plan::SubqueryScan {
            subquery, lateral, ..
        } => *lateral || contains_subplan(subquery),
        Plan::SetOp { left, right, .. } => contains_subplan(left) || contains_subplan(right),
        Plan::With { ctes, body } => {
            ctes.iter().flat_map(CtePlan::plans).any(contains_subplan) || contains_subplan(body)
        }
        Plan::Update {
            from,
            assignments,
            filter,
            returning,
            ..
        } => {
            assignments.iter().any(|(_, e)| expr_contains_subplan(e))
                || filter.as_ref().is_some_and(expr_contains_subplan)
                || any(returning)
                || from.as_ref().is_some_and(|f| contains_subplan(f))
        }
        Plan::Delete {
            filter, returning, ..
        } => filter.as_ref().is_some_and(expr_contains_subplan) || any(returning),
        // Deliberately **wider** than `walk_level`'s `Plan::Insert` arm, which visits
        // only `RETURNING` and the `ON CONFLICT` action. This is a pre-check whose only
        // job is to keep the walk off statements that have nothing below; over-reporting
        // costs one no-op walk, while under-reporting would skip the walk entirely and
        // is exactly how the `INSERT` clauses' nested levels went unjudged.
        Plan::Insert {
            rows,
            returning,
            on_conflict,
            ..
        } => {
            let rows_carry = match rows {
                InsertRows::Values { rows, .. } => rows.iter().any(|row| any(row)),
                InsertRows::Select { source, .. } => contains_subplan(source),
            };
            rows_carry
                || any(returning)
                || on_conflict
                    .as_ref()
                    .is_some_and(|c| on_conflict_contains_subplan(&c.action))
        }
        // Relation leaves and every non-query statement — see `walk_level`'s
        // matching arm for why none of them is descended.
        Plan::Scan { .. }
        | Plan::VirtualScan { .. }
        | Plan::CteScan { .. }
        | Plan::Empty
        | Plan::Copy { .. }
        | Plan::CreateTable { .. }
        | Plan::DropTable { .. }
        | Plan::Truncate { .. }
        | Plan::CreateIndex { .. }
        | Plan::DropIndex { .. }
        | Plan::CreateType { .. }
        | Plan::DropType { .. }
        | Plan::DropSchema { .. }
        | Plan::CreateSchema { .. }
        | Plan::AlterTableAddColumn { .. }
        | Plan::AlterTableDropColumn { .. }
        | Plan::AlterTableDropConstraint { .. }
        | Plan::AlterTableAddCheck { .. }
        | Plan::AlterTableAddConstraint { .. }
        | Plan::AlterTableSetDefault { .. }
        | Plan::AlterTableSetNotNull { .. }
        | Plan::AlterTableDropNotNull { .. }
        | Plan::AlterTableRename { .. }
        | Plan::AlterTableRenameColumn { .. }
        | Plan::AlterTableRenameConstraint { .. }
        | Plan::AlterTableValidateConstraint { .. }
        | Plan::AlterTableAddIdentity { .. }
        | Plan::CreateSequence { .. }
        | Plan::AlterSequence { .. }
        | Plan::DropSequence { .. }
        | Plan::Noop { .. }
        | Plan::AlterTableUnperformed { .. }
        | Plan::Savepoint { .. }
        | Plan::RollbackToSavepoint { .. }
        | Plan::ReleaseSavepoint { .. }
        | Plan::BeginTransaction { .. }
        | Plan::CommitTransaction
        | Plan::RollbackTransaction
        | Plan::DoBlock { .. } => false,
    }
}

/// Whether an `ON CONFLICT` action embeds a sub-plan — the `DO UPDATE` assignments'
/// right-hand sides and the action's `WHERE`; a `DO NOTHING` carries neither.
fn on_conflict_contains_subplan(action: &OnConflictAction) -> bool {
    match action {
        OnConflictAction::DoNothing => false,
        OnConflictAction::DoUpdate {
            assignments,
            where_predicate,
        } => {
            assignments.iter().any(|(_, e)| expr_contains_subplan(e))
                || where_predicate.as_ref().is_some_and(expr_contains_subplan)
        }
    }
}

/// Whether `expr` embeds a sub-plan anywhere within it.
fn expr_contains_subplan(expr: &Expr) -> bool {
    if matches!(
        expr,
        Expr::Subquery { .. } | Expr::Exists { .. } | Expr::InSubquery { .. }
    ) {
        return true;
    }
    let mut found = false;
    expr.for_each_child(|child| {
        found = found || expr_contains_subplan(child);
    });
    found
}

/// The relations addressable by name from **one** query level of `plan`.
///
/// Walks only the same-level structure — through the row-shaping nodes and joins,
/// stopping at each relation leaf. A nested level (a derived table's inner plan, a
/// set-op arm) contributes its *output* columns as one relation, never its internals.
///
/// Any node that introduces a relation this walker cannot fully enumerate registers it
/// **non-exhaustively** — under its name where there is one, opaque where there is not —
/// so a name it might carry stops here instead of
/// escaping to an enclosing level and binding to a same-named relation there. That is
/// the whole guard against the chaining turning a safe over-rejection into a
/// silently wrong cast, so the conservative arms below are load-bearing, not filler.
fn level_scope(plan: &Plan, schema: &Schema) -> ColumnScope {
    let mut scope = ColumnScope::default();
    push_level_relations(&mut scope, plan, schema);
    scope
}

/// [`level_scope`]'s recursive body.
fn push_level_relations(scope: &mut ColumnScope, plan: &Plan, schema: &Schema) {
    match plan {
        Plan::LockRows { input, .. } => push_level_relations(scope, input, schema),
        Plan::Scan { table, alias } => {
            if let Some(t) = schema.get_table(table) {
                scope.push_stored_relation(scan_effective_name(table, alias), t);
            } else {
                // A scan of a table the schema has no entry for: the *name* is known —
                // it is the FROM item's — and only the columns are unknowable, so the
                // relation registers non-exhaustively. Registering nothing would let a
                // closed scope answer `42P01` for a qualifier the statement plainly
                // writes, where the execute-time `42P01` for the table is the error
                // 18.6 gives.
                scope.push_partial_relation(scan_effective_name(table, alias), HashMap::new());
            }
        }
        #[cfg(feature = "index_acceleration")]
        Plan::IndexScan { table, alias, .. }
        | Plan::IndexRangeScan { table, alias, .. }
        | Plan::GinScan { table, alias, .. } => {
            if let Some(t) = schema.get_table(table) {
                scope.push_stored_relation(scan_effective_name(table, alias), t);
            } else {
                scope.push_partial_relation(scan_effective_name(table, alias), HashMap::new());
            }
        }
        Plan::VirtualScan {
            catalog_table,
            alias,
        } => {
            let name = alias
                .clone()
                .unwrap_or_else(|| catalog_table.name().to_string());
            // **Non-exhaustive for every catalog view, including the ten that are
            // complete.** pglet emits a strict subset of 18.6's columns for nine of the
            // 17 relations it models (`information_schema.columns` 17 of 44, `pg_class` 9
            // of 34, `pg_attribute` 12 of 25, …), and reading the seven
            // `columns_complete` calls incomplete as complete would turn `SELECT <a column
            // only 18.6's view has> FROM information_schema.columns WHERE …` — which both
            // engines answer — into a false `42703`. This builder does not consult
            // `CatalogTable::columns_complete` and registers every view partially, which
            // is a **weaker** verdict than `build_column_scope`'s and therefore safe: it
            // can only decline to refuse. Closing the ten here is a separate change with
            // its own polarities to measure, not a follow-on from that one.
            scope.push_partial_relation(
                name,
                crate::planner::build_desc_type_map(&catalog_table.columns()),
            );
        }
        Plan::CteScan { alias, columns, .. } => {
            scope.push_derived_relation(alias.clone(), columns);
        }
        Plan::SubqueryScan {
            subquery,
            alias,
            column_aliases,
            cte_rank: _,
            lateral: _,
        } => {
            scope.push_derived_relation(
                alias.clone(),
                &super::alias_relation_columns(subquery.output_columns(schema), column_aliases),
            );
        }
        // Row-shaping nodes pass their input's relations through unchanged.
        Plan::Filter { input, .. }
        | Plan::Project { input, .. }
        | Plan::Sort { input, .. }
        | Plan::Distinct { input }
        | Plan::DistinctOn { input, .. }
        | Plan::Limit { input, .. }
        | Plan::Aggregate { input, .. }
        | Plan::JunkFilter { input, .. }
        | Plan::Window { input, .. } => push_level_relations(scope, input, schema),
        Plan::Join {
            left, right, using, ..
        } => {
            // A `USING` column is *one* column however many sides declare it, so the
            // binding gate must not count it once per input relation.
            scope.push_merged_names(using.iter().cloned());
            push_level_relations(scope, left, schema);
            push_level_relations(scope, right, schema);
        }
        // A `WITH` / `WITH RECURSIVE` body carries this level's relations.
        Plan::With { body, .. } => {
            push_level_relations(scope, body, schema);
        }
        // A FROM-clause function is a named relation like any other — Postgres's
        // `chooseScalarFunctionAlias` gives it the explicit alias, else the function's
        // name — and `plan_relations` registers it that way.
        Plan::FunctionScan { alias, .. } => {
            scope.push_derived_relation(alias.clone(), &plan.output_columns(schema));
        }
        // A set-op node's output columns are not addressable by relation name at all,
        // so it is opaque: a bare name might belong here.
        Plan::SetOp { .. } => scope.push_opaque_relation(),
        // No FROM at all: `Values` and `ProjectUnnest` name no relation, and neither
        // does a bare statement node. Nothing to add, nothing to hide.
        Plan::Values { .. } | Plan::ProjectUnnest { .. } | Plan::Empty => {}
        // The `UPDATE`/`DELETE` target relation, under the name a qualified reference
        // must spell (its alias if it has one) — mirroring the scope `lower_update` /
        // `lower_delete` build — plus every relation an `UPDATE … FROM` introduces.
        Plan::Update {
            table, alias, from, ..
        } => {
            push_target_relation(scope, table, alias.as_deref(), schema);
            if let Some(source) = from {
                push_level_relations(scope, source, schema);
            }
        }
        Plan::Delete { table, alias, .. } => {
            push_target_relation(scope, table, alias.as_deref(), schema);
        }
        // Every other node is a statement, not a query level a column reference can
        // resolve against. Reaching one means this walker's model of the plan shape is
        // wrong, so register an opaque relation rather than silently claiming the level
        // is fully enumerated.
        //
        // `Plan::Insert` is here **deliberately**, though [`walk_level`] now has an arm
        // for it: that arm builds a scope per clause (`RETURNING` and the `ON CONFLICT`
        // action have different namespaces) and never reads the `here` this function
        // feeds, so nothing consumes an `INSERT`'s level scope. Measured rather than
        // assumed — giving it a `push_target_relation` arm left every answer unchanged:
        // the four refusals and two accepts in
        // `crates/pglet/tests/insert_clause_subplan_binding.rs`, the data-modifying-CTE
        // spellings of the first two, `cargo test -p pglet_sql`, and the whole fixture
        // corpus.
        Plan::Insert { .. }
        | Plan::Copy { .. }
        | Plan::CreateTable { .. }
        | Plan::DropTable { .. }
        | Plan::Truncate { .. }
        | Plan::CreateIndex { .. }
        | Plan::DropIndex { .. }
        | Plan::CreateType { .. }
        | Plan::DropType { .. }
        | Plan::DropSchema { .. }
        | Plan::CreateSchema { .. }
        | Plan::AlterTableAddColumn { .. }
        | Plan::AlterTableDropColumn { .. }
        | Plan::AlterTableDropConstraint { .. }
        | Plan::AlterTableAddCheck { .. }
        | Plan::AlterTableAddConstraint { .. }
        | Plan::AlterTableSetDefault { .. }
        | Plan::AlterTableSetNotNull { .. }
        | Plan::AlterTableDropNotNull { .. }
        | Plan::AlterTableRename { .. }
        | Plan::AlterTableRenameColumn { .. }
        | Plan::AlterTableRenameConstraint { .. }
        | Plan::AlterTableValidateConstraint { .. }
        | Plan::AlterTableAddIdentity { .. }
        | Plan::CreateSequence { .. }
        | Plan::AlterSequence { .. }
        | Plan::DropSequence { .. }
        | Plan::Noop { .. }
        | Plan::AlterTableUnperformed { .. }
        | Plan::Savepoint { .. }
        | Plan::RollbackToSavepoint { .. }
        | Plan::ReleaseSavepoint { .. }
        | Plan::BeginTransaction { .. }
        | Plan::CommitTransaction
        | Plan::RollbackTransaction
        | Plan::DoBlock { .. } => scope.push_opaque_relation(),
    }
}

/// Register a DML target relation under its effective name, sealing when the schema
/// has no entry for it (the columns are then unknowable, so a name must not escape to
/// an enclosing level).
fn push_target_relation(
    scope: &mut ColumnScope,
    table: &str,
    alias: Option<&str>,
    schema: &Schema,
) {
    if let Some(t) = schema.get_table(table) {
        scope.push_stored_relation(alias.unwrap_or(table).to_string(), t);
    } else {
        // The target's effective name is known even when the schema has no entry for
        // it; only its columns are not. See the `Plan::Scan` arm.
        scope.push_partial_relation(alias.unwrap_or(table).to_string(), HashMap::new());
    }
}

// ---------------------------------------------------------------------------
// The run-once proof
// ---------------------------------------------------------------------------
//
// A sub-plan whose answer cannot change from one enclosing row to the next runs once
// per statement (`Correlation::Uncorrelated`, the executor's `SubplanMemo`). The proof
// rides this walk rather than keeping a second scoping model: every column reference
// the walk resolves inside a sub-plan is judged by the scope it was resolved against
// ([`ColumnScope::binding_relations`]), and the sub-plan is uncorrelated when none
// binds to a relation of the chain it was descended under — by relation identity,
// since a `LATERAL` item's chain makes level numbers unfit to say "outside". A
// reference whose binding is anything but certain counts as reading outside.
//
// Three things make the verdict `Unproven` besides a reference reading outside, each
// the conservative side: a column reference in the finished sub-plan the walk never
// judged (an expression this walk does not reach is one whose binding nobody
// checked), a `CteScan` anywhere in it (a recursive CTE's working table changes
// between iterations), and an error. A verdict set at a pass over an incomplete chain
// stays sound: a reference bound at a level inside the sub-plan binds there however
// far the chain grows outward, since both walks stop at the first claimant.
//
// The coverage check compares addresses ([`Proof::judged`]), which holds while no
// judged `Column` is freed before the check: a rewrite that replaced a judged node and
// then built a new `Column` could hand it a judged node's address, and the new one would
// pass unjudged. One rewrite does both: `lift_correlated_probe` clones a filter's
// other conjuncts into an index probe's residual and drops the filter it judged, so a
// clone may take a freed judged node's address. A sub-plan holding such a clone may be
// called uncorrelated when it is not; the executor's seal (`EvalEnv::sealed`) turns
// that into `XX000`, never an answer. No such verdict has been measured.

thread_local! {
    /// The sub-plans whose proof is open on this thread, innermost last, and the
    /// references the walk has judged since the outermost opened.
    static PROOF: RefCell<Proof> = RefCell::new(Proof::default());
}

#[derive(Default)]
struct Proof {
    open: Vec<OpenProof>,
    judged: Vec<*const Expr>,
}

struct OpenProof {
    /// The relations of the chain the sub-plan was descended under, sorted.
    outside: Vec<u64>,
    reads_outside: bool,
    /// Where in [`Proof::judged`] this sub-plan's references start.
    judged_from: usize,
}

/// One sub-plan's entry in [`PROOF`], popped when this is closed or dropped, so a walk
/// that unwinds leaves the thread's proof state as it found it.
struct OpenedProof {
    closed: bool,
}

impl OpenedProof {
    fn open(outside: Vec<u64>) -> Self {
        PROOF.with_borrow_mut(|proof| {
            let judged_from = proof.judged.len();
            proof.open.push(OpenProof {
                outside,
                reads_outside: false,
                judged_from,
            });
        });
        Self { closed: false }
    }

    /// Pop the entry: whether a reference read outside, and the references judged
    /// inside the sub-plan (none needed where one read outside).
    fn close(mut self) -> (bool, HashSet<*const Expr>) {
        self.closed = true;
        PROOF.with_borrow_mut(|proof| {
            let Some(open) = proof.open.pop() else {
                return (true, HashSet::new());
            };
            let judged: HashSet<*const Expr> = if open.reads_outside {
                HashSet::new()
            } else {
                proof
                    .judged
                    .get(open.judged_from..)
                    .unwrap_or_default()
                    .iter()
                    .copied()
                    .collect()
            };
            if proof.open.is_empty() {
                proof.judged.clear();
            }
            (open.reads_outside, judged)
        })
    }
}

impl Drop for OpenedProof {
    fn drop(&mut self) {
        if self.closed {
            return;
        }
        let _ = PROOF.try_with(|cell| {
            if let Ok(mut proof) = cell.try_borrow_mut() {
                proof.open.pop();
                if proof.open.is_empty() {
                    proof.judged.clear();
                }
            }
        });
    }
}

/// [`resolve_level`] over the sub-plan of an `Expr::Subquery` / `Exists` / `InSubquery`,
/// setting its [`Correlation`] from what the walk judged inside it.
fn resolve_subplan(
    plan: &mut Plan,
    correlation: &mut CorrelationFact,
    here: &ColumnScope,
    schema: &Schema,
    chain_is_complete: bool,
) -> Result<()> {
    let mut outside = here.relation_ids();
    outside.sort_unstable();
    let opened = OpenedProof::open(outside);
    let resolved = resolve_level(plan, here, schema, chain_is_complete);
    let (reads_outside, judged) = opened.close();
    correlation.set(
        if resolved.is_ok() && !reads_outside && all_references_judged(plan, &judged) {
            Correlation::Uncorrelated
        } else {
            Correlation::Unproven
        },
    );
    resolved
}

/// Whether an `EXISTS` sub-plan's filter may stop at its first match
/// ([`EarlyStop`]), or its bare relation at its first row. Only where the planner drops
/// the sub-plan's target list ([`TargetList::Dropped`]): `source` is the node
/// [`Plan::exists_source`] returned then, and the list and dropped clauses above it are
/// never evaluated, so nothing reads which row matched first. There, a source that reads
/// one relation itself ([`Plan::reads_one_relation`]) evaluates nothing per row; and a
/// filter over one relation stops early where its predicate is one the residual
/// whitelist admits (`super::index_selection`'s `dml_residual_is_certain`) — conjuncts
/// that cannot fail once planning accepted the statement and call nothing, a comparison
/// with an enclosing level's column admitted where
/// `ColumnScope::comparison_with_enclosing_is_legal` proves the pair has an operator.
/// Such a filter raises nothing and runs no side effect over the rows after its first
/// match, so stopping there is unobservable.
///
/// Judged after the sub-plan's own walk, over the plan it left (a lifted probe's residual
/// included), against `here`, the sub-plan's level chained in front of the enclosing
/// ones as that walk chained it. Monotone as [`Correlation`] is: an enclosing binding an incomplete chain
/// proves stays proved as the chain grows, so a verdict from an earlier pass is sound and
/// the last pass's stands.
#[cfg(feature = "index_acceleration")]
fn early_stop_verdict(source: Option<&Plan>, here: &ColumnScope, schema: &Schema) -> EarlyStop {
    let (input, predicate) = match source {
        Some(Plan::Filter { input, predicate }) => (&**input, predicate),
        // A bare relation evaluates nothing over its rows: its first row ends the read.
        Some(bare) if bare.reads_one_relation().is_some() => {
            return EarlyStop::Unobservable;
        }
        _ => return EarlyStop::Unproven,
    };
    let Some((table, alias)) = input.reads_one_relation() else {
        return EarlyStop::Unproven;
    };
    let enclosing_comparison =
        |own: &Expr, enclosing: &Expr| here.comparison_with_enclosing_is_legal(own, enclosing);
    if super::index_selection::dml_residual_is_certain(
        predicate,
        table,
        alias,
        schema,
        &enclosing_comparison,
    ) {
        EarlyStop::Unobservable
    } else {
        EarlyStop::Unproven
    }
}

/// The stripped build proves no filter unobservable: without the residual whitelist an
/// `EXISTS` filter runs over every row.
#[cfg(not(feature = "index_acceleration"))]
const fn early_stop_verdict(
    _source: Option<&Plan>,
    _here: &ColumnScope,
    _schema: &Schema,
) -> EarlyStop {
    EarlyStop::Unproven
}

/// Judge the column references `expr` holds at this level — not inside a sub-plan,
/// whose own level judges them — against `here`, for every sub-plan whose proof is open.
fn judge_references(expr: &Expr, here: &ColumnScope) {
    PROOF.with_borrow_mut(|proof| {
        if proof.open.is_empty() {
            return;
        }
        // An explicit stack: an operator chain can be as deep as the depth limit allows.
        let mut stack = vec![expr];
        while let Some(e) = stack.pop() {
            if let Expr::Column { table, name } = e {
                let bound = here.binding_relations(table.as_deref(), name);
                for open in &mut proof.open {
                    let outside = bound.clone().is_none_or(|mut ids| {
                        ids.any(|id| open.outside.binary_search(&id).is_ok())
                    });
                    open.reads_outside |= outside;
                }
                proof.judged.push(std::ptr::from_ref(e));
            }
            e.for_each_child(|child| stack.push(child));
        }
    });
}

/// Whether the walk judged every column reference in `plan`, its sub-plans' included,
/// and `plan` reads no CTE.
fn all_references_judged(plan: &Plan, judged: &HashSet<*const Expr>) -> bool {
    let mut reads_cte = false;
    let mut unjudged = false;
    crate::depth::for_each_node(
        plan,
        &mut |node| reads_cte |= matches!(node, Plan::CteScan { .. }),
        &mut |expr| {
            unjudged |=
                matches!(expr, Expr::Column { .. }) && !judged.contains(&std::ptr::from_ref(expr));
        },
    );
    !reads_cte && !unjudged
}
