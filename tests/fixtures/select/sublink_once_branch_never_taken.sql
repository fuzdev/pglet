-- A run-once sub-plan runs on first use, so one in a branch no row takes never runs and
-- its error is never raised.
-- @test
SELECT CASE WHEN g > 10 THEN (SELECT 1 / (x - x) FROM generate_series(1, 1) x) ELSE 0 END AS v FROM generate_series(1, 3) g;
