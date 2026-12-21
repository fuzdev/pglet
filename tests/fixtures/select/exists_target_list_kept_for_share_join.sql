-- 18.7 keeps the whole sub-select under a row-locking clause over a join with a relation, so its target list is evaluated over
-- the row it reads, and `10 / 0` raises.
-- @expect-error: division by zero
-- @profile-lock
-- @setup
CREATE TABLE etl_kfj (x INT, v INT);
INSERT INTO etl_kfj VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_kfj, generate_series(1, 1) AS g WHERE v = 0 FOR SHARE);
