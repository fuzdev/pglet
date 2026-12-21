-- 18.7's `simplify_EXISTS_query` drops an `EXISTS` sub-select's target list, so a
-- list that fails on a row it reads (`10 / 0`) is never evaluated.
-- @profile-lock
-- @setup
CREATE TABLE etl_b (x INT, v INT);
INSERT INTO etl_b VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_b);
