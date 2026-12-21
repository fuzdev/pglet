-- A `LIMIT 0` is not dropped (18.7 simplifies only a positive or NULL count), and
-- 18.7 fetches no row under it: `f`. pglet runs the sub-select whole and raises
-- `22012`, `EDGES.md` row 320's `LIMIT 0` member; dropping it would answer `t`.
-- @expect-error: division by zero
-- @profile-lock
-- @setup
CREATE TABLE etl_lz (x INT, v INT);
INSERT INTO etl_lz VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_lz LIMIT 0);
