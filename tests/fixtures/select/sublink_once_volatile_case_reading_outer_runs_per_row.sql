-- The control: a sub-plan that reads the enclosing row in a branch no row takes is still
-- correlated — the reference decides, not whether it is reached.
-- @test
SELECT count(DISTINCT r) AS draws FROM (SELECT (SELECT CASE WHEN random() > 2 THEN g ELSE random() END) AS r FROM generate_series(1, 4) g) s;
