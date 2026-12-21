-- A `LIMIT ALL` limits nothing, so it is dropped with the list.
-- @profile-lock
-- @setup
CREATE TABLE etl_la (x INT, v INT);
INSERT INTO etl_la VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_la LIMIT ALL);
