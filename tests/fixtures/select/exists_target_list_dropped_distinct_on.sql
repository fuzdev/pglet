-- `DISTINCT ON` is dropped with the list, its key with it.
-- @profile-lock
-- @setup
CREATE TABLE etl_do (x INT, v INT);
INSERT INTO etl_do VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT DISTINCT ON (10 / v) x FROM etl_do);
