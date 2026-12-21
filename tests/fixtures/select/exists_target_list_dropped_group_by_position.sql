-- A `GROUP BY` with no aggregate is dropped with the list.
-- @profile-lock
-- @setup
CREATE TABLE etl_g (x INT, v INT);
INSERT INTO etl_g VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_g GROUP BY 1);
