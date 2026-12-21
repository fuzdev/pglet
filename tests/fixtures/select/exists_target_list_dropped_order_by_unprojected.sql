-- An `ORDER BY` key naming a table column the list does not project is bound before
-- the query runs, so it is dropped with the list.
-- @profile-lock
-- @setup
CREATE TABLE etl_obu (x INT, v INT);
INSERT INTO etl_obu VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_obu ORDER BY x);
