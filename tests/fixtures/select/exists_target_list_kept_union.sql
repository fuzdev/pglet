-- 18.7 keeps the whole sub-select under a set operation, so its target list is evaluated over
-- the row it reads, and `10 / 0` raises.
-- @expect-error: division by zero
-- @profile-lock
-- @setup
CREATE TABLE etl_ku (x INT, v INT);
INSERT INTO etl_ku VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_ku UNION SELECT 1);
