-- A conjunct decided false before it is reached leaves a run-once sub-plan unrun.
-- @test
SELECT g FROM generate_series(1, 3) g WHERE g > 10 AND g = (SELECT 1 / (x - x) FROM generate_series(1, 1) x);
