-- A run-once sub-plan first used at the second row raises there, as it did per row.
-- @expect-error: 22012 — division by zero
-- @test
SELECT CASE WHEN g = 2 THEN (SELECT 1 / (x - x) FROM generate_series(1, 1) x) ELSE 0 END AS v FROM generate_series(1, 3) g;
