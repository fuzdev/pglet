-- A failing `WHERE` is not the target list: 18.7 evaluates it, and the first row's
-- `10 / 0` raises.
-- @expect-error: division by zero
-- @profile-lock
-- @setup
CREATE TABLE etl_kf (x INT, v INT);
INSERT INTO etl_kf VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 1 FROM etl_kf WHERE 10 / v > 0);
