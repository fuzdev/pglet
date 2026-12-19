-- An uncorrelated `IN` sub-plan runs once per statement: every row that matches matches
-- the one value drawn, so the matching rows share one residue.
-- @test
SELECT count(DISTINCT g % 6) <= 1 AS one_draw FROM generate_series(1, 600) g WHERE (g % 6) IN (SELECT (random() * 5)::int);
