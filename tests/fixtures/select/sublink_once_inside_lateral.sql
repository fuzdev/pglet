-- Inside a `LATERAL` item, a sub-plan that reads nothing of the join's left side runs once
-- per statement.
-- @test
SELECT count(DISTINCT z.v) AS draws FROM generate_series(1, 4) g, LATERAL (SELECT (SELECT random()) + g * 0 AS v) z;
