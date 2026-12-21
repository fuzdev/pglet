-- `ORDER BY` is dropped with the list, here a key naming the list's failing item.
-- @profile-lock
-- @setup
CREATE TABLE etl_op (x INT, v INT);
INSERT INTO etl_op VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_op ORDER BY 1);
