-- An uncorrelated scalar subquery runs once per statement, as 18.7's parameter-free
-- initPlan does: one `random()` draw shared by every row, so one distinct value.
-- @test
SELECT count(DISTINCT r) AS draws FROM (SELECT (SELECT random()) AS r FROM generate_series(1, 8) g) s;
