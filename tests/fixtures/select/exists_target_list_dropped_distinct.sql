-- `DISTINCT` is dropped with the list it deduplicates.
-- @profile-lock
-- @setup
CREATE TABLE etl_d (x INT, v INT);
INSERT INTO etl_d VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT DISTINCT 10 / v FROM etl_d);
