-- `clock_timestamp()` in an uncorrelated scalar subquery is read once per statement.
-- @test
SELECT count(DISTINCT t) AS reads FROM (SELECT (SELECT clock_timestamp()) AS t FROM generate_series(1, 50) g) s;
