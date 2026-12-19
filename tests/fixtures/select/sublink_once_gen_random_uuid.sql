-- `gen_random_uuid()` in an uncorrelated scalar subquery is drawn once per statement.
-- @test
SELECT count(DISTINCT u) AS draws FROM (SELECT (SELECT gen_random_uuid()) AS u FROM generate_series(1, 5) g) s;
