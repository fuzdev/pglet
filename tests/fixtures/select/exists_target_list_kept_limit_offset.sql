-- 18.7 keeps the whole sub-select under an `OFFSET` beside a `LIMIT 1`, so its target list is evaluated over
-- the row it reads, and `10 / 0` raises.
-- @expect-error: division by zero
-- @profile-lock
-- @setup
CREATE TABLE etl_klo (x INT, v INT);
INSERT INTO etl_klo VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_klo WHERE v = 0 LIMIT 1 OFFSET 0);
