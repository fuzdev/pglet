-- A set operation's arms are levels of the sub-plan, so reading only them keeps it
-- uncorrelated.
-- @test
SELECT count(DISTINCT r) AS draws FROM (SELECT (SELECT u.r FROM (SELECT random() AS r UNION ALL SELECT 2) u LIMIT 1) AS r FROM generate_series(1, 4) g) s;
