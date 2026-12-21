-- A `LIMIT $1` bound to a positive count is dropped with the list, as 18.7's custom
-- plan folds the parameter to a constant.
-- @profile-lock
-- @param $1 int8 1
-- @setup
CREATE TABLE etl_lp (x INT, v INT);
INSERT INTO etl_lp VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_lp LIMIT $1);
