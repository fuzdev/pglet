-- 18.7 keeps the whole sub-select under an aggregate, so its target list is evaluated over
-- the row it reads, and `10 / 0` raises.
-- @expect-error: division by zero
-- @profile-lock
-- @setup
CREATE TABLE etl_ka (x INT, v INT);
INSERT INTO etl_ka VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT sum(10 / v) FROM etl_ka);
