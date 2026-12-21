-- A `LIMIT $1` bound to NULL limits nothing, so it is dropped with the list.
-- @profile-lock
-- @param $1 int8 NULL
-- @setup
CREATE TABLE etl_lpn (x INT, v INT);
INSERT INTO etl_lpn VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_lpn LIMIT $1);
