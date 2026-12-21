-- A `LIMIT 1` is dropped with the list: a constant positive count cannot empty the
-- sub-select.
-- @profile-lock
-- @setup
CREATE TABLE etl_l1 (x INT, v INT);
INSERT INTO etl_l1 VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_l1 LIMIT 1);
