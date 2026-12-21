-- `ORDER BY` is dropped with the list, here a failing key of its own.
-- @profile-lock
-- @setup
CREATE TABLE etl_oe (x INT, v INT);
INSERT INTO etl_oe VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 1 FROM etl_oe ORDER BY 10 / v);
