-- An uncorrelated `EXISTS` runs once per statement, so it keeps every row or none.
-- @test
SELECT count(*) IN (0, 100) AS all_or_none FROM generate_series(1, 100) g WHERE EXISTS (SELECT 1 WHERE random() < 0.5);
