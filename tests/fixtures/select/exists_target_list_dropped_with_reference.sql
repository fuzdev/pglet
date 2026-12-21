-- A sub-select reading an enclosing `WITH` query drops its list as any other does.
-- @profile-lock
-- @setup
CREATE TABLE etl_w (x INT, v INT);
INSERT INTO etl_w VALUES (2, 0), (1, 5);
-- @test
WITH c AS (SELECT 1 AS one) SELECT EXISTS (SELECT 10 / v FROM etl_w, c);
