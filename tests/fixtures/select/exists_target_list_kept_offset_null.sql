-- 18.7 keeps the whole sub-select under an `OFFSET`, `NULL` included, so its target list is evaluated over
-- the row it reads, and `10 / 0` raises.
-- @expect-error: division by zero
-- @profile-lock
-- @setup
CREATE TABLE etl_kon (x INT, v INT);
INSERT INTO etl_kon VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_kon WHERE v = 0 OFFSET NULL);
