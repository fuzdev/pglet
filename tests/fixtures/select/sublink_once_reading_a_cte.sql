-- A sub-plan reading a CTE of the statement reads nothing of the enclosing row.
-- @test
WITH c AS (SELECT random() AS r FROM generate_series(1, 4)) SELECT count(DISTINCT v) AS draws FROM (SELECT (SELECT r FROM c LIMIT 1) AS v FROM generate_series(1, 4) g) s;
