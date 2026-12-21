-- `FOR READ ONLY` locks nothing.
-- @profile-lock
-- @setup
CREATE TABLE etl_ro (x INT, v INT);
INSERT INTO etl_ro VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_ro FOR READ ONLY);
