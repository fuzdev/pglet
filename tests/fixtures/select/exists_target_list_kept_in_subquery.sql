-- `IN (SELECT …)` is not `EXISTS`: its list is its value, evaluated over every row.
-- @expect-error: division by zero
-- @profile-lock
-- @setup
CREATE TABLE etl_ki (x INT, v INT);
INSERT INTO etl_ki VALUES (2, 0), (1, 5);
CREATE TABLE etl_ki_o (x INT);
INSERT INTO etl_ki_o VALUES (1), (2), (3);
-- @test
SELECT x FROM etl_ki_o WHERE x IN (SELECT 10 / v * 0 + x FROM etl_ki) ORDER BY 1;
