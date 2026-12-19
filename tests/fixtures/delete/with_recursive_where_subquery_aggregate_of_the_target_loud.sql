-- An aggregate in a `DELETE`'s `WHERE` subquery whose argument names only the target's
-- columns belongs to the `DELETE`'s level, where 18.7 refuses it, also when the subquery
-- reads a statement-level `WITH RECURSIVE` entry: the refusal runs on the bare `DELETE`
-- before its `WITH` wraps it (`EDGES.md` row 303).
-- @expect-error: aggregate functions are not allowed in WHERE (42803)
-- @setup
CREATE TABLE wr_t (a INT);
INSERT INTO wr_t VALUES (1), (2), (3);
-- @test
WITH RECURSIVE r(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM r WHERE n < 3) DELETE FROM wr_t WHERE a = (SELECT max(wr_t.a) FROM r);
