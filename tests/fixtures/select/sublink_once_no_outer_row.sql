-- Over no enclosing row, a run-once sub-plan never runs.
-- @test
SELECT (SELECT 1 / (x - x) FROM generate_series(1, 1) x) AS v FROM generate_series(1, 0) g;
