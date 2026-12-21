-- A `DELETE` whose `WHERE EXISTS` sub-select's list would fail deletes the rows
-- with a match.
-- @profile-lock
-- @setup
CREATE TABLE etl_del (x INT, v INT);
INSERT INTO etl_del VALUES (2, 0), (1, 5);
CREATE TABLE etl_del_o (x INT);
INSERT INTO etl_del_o VALUES (1), (2), (3);
-- @test
DELETE FROM etl_del_o o WHERE EXISTS (SELECT 10 / i.v FROM etl_del i WHERE i.x = o.x) RETURNING x;
