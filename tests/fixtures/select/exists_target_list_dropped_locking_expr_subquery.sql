-- A row-locking clause inside an expression sub-select is that sub-select's level,
-- not the enclosing `EXISTS` sub-select's, which 18.7 still simplifies.
-- @profile-lock
-- @setup
CREATE TABLE etl_les (x INT, v INT);
INSERT INTO etl_les VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_les WHERE x IN (SELECT x FROM etl_les FOR UPDATE));
