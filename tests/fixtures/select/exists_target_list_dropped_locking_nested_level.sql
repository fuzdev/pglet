-- A row-locking clause on a derived table is that level's, not the `EXISTS`
-- sub-select's, which 18.7 still simplifies.
-- @profile-lock
-- @setup
CREATE TABLE etl_lnl (x INT, v INT);
INSERT INTO etl_lnl VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM (SELECT * FROM etl_lnl FOR UPDATE) AS s);
