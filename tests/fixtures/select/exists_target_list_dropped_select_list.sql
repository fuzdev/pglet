-- An `EXISTS` in a select list drops its sub-select's list per row.
-- @profile-lock
-- @setup
CREATE TABLE etl_sl (x INT, v INT);
INSERT INTO etl_sl VALUES (2, 0), (1, 5);
CREATE TABLE etl_sl_o (x INT);
INSERT INTO etl_sl_o VALUES (1), (2), (3);
-- @test
SELECT o.x, EXISTS (SELECT 10 / i.v FROM etl_sl i WHERE i.x = o.x) AS e FROM etl_sl_o o ORDER BY 1;
