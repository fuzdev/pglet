-- An uncorrelated sub-plan inside a correlated one runs once per statement, not once per
-- evaluation of the one around it: 18.7's `ExecReScan` leaves a parameter-free initPlan
-- alone.
-- @test
SELECT count(DISTINCT r) AS draws FROM (SELECT (SELECT (SELECT random()) + g * 0) AS r FROM generate_series(1, 4) g) s;
