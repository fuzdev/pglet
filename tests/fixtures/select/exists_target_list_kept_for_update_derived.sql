-- 18.7 keeps the whole sub-select under a row-locking clause over a derived table, so its target list is evaluated over
-- the row it reads, and `10 / 0` raises.
-- @expect-error: division by zero
-- @profile-lock
-- @setup
CREATE TABLE etl_kfd (x INT, v INT);
INSERT INTO etl_kfd VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM (SELECT * FROM etl_kfd) AS s WHERE v = 0 FOR UPDATE);
