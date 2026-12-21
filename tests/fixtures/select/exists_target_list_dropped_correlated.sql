-- A correlated `EXISTS` drops its list per outer row: the rows with a match are
-- kept, whatever the list would divide by.
-- @profile-lock
-- @setup
CREATE TABLE etl_c (x INT, v INT);
INSERT INTO etl_c VALUES (2, 0), (1, 5);
CREATE TABLE etl_c_o (x INT);
INSERT INTO etl_c_o VALUES (1), (2), (3);
-- @test
SELECT x FROM etl_c_o o WHERE EXISTS (SELECT 10 / i.v FROM etl_c i WHERE i.x = o.x) ORDER BY 1;
