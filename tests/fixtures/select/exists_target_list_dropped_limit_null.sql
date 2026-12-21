-- A `LIMIT NULL` limits nothing, so it is dropped with the list.
-- @profile-lock
-- @setup
CREATE TABLE etl_ln (x INT, v INT);
INSERT INTO etl_ln VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_ln LIMIT NULL);
