-- 18.7 drops the list and answers `t`. pglet evaluates a list holding a scalar
-- subquery, whose own list plan time does not type whole, so `1 / 0` raises
-- (`EDGES.md` row 320).
-- @expect-error: division by zero
-- @profile-lock
-- @setup
CREATE TABLE etl_sq (x INT, v INT);
INSERT INTO etl_sq VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT (SELECT 1 / 0) FROM etl_sq);
