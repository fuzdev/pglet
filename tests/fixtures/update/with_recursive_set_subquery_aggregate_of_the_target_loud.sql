-- An aggregate in an `UPDATE`'s `SET` subquery whose argument names only the target's
-- columns belongs to the `UPDATE`'s level, where 18.7 refuses it, also when the subquery
-- reads a statement-level `WITH RECURSIVE` entry: the refusal runs on the bare `UPDATE`
-- before its `WITH` wraps it (`EDGES.md` row 303).
-- @expect-error: aggregate functions are not allowed in UPDATE (42803)
-- @setup
CREATE TABLE ur_t (a INT);
INSERT INTO ur_t VALUES (1), (2), (3);
-- @test
WITH RECURSIVE r(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM r WHERE n < 3) UPDATE ur_t SET a = (SELECT max(ur_t.a) FROM r);
