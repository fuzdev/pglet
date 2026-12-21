-- 18.7 keeps the whole sub-select under a `FOR UPDATE OF` list naming its table, so
-- its target list is evaluated over the row it reads, and `10 / 0` raises.
-- @expect-error: division by zero
-- @profile-lock
-- @setup
CREATE TABLE etl_kfo (x INT, v INT);
INSERT INTO etl_kfo VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_kfo WHERE v = 0 FOR UPDATE OF etl_kfo);
