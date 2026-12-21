-- 18.7 keeps the whole sub-select under an aggregate written only in `ORDER BY`, so its target list is evaluated over
-- the row it reads, and `10 / 0` raises.
-- @expect-error: division by zero
-- @profile-lock
-- @setup
CREATE TABLE etl_kao (x INT, v INT);
INSERT INTO etl_kao VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_kao WHERE v = 0 GROUP BY v ORDER BY count(*));
