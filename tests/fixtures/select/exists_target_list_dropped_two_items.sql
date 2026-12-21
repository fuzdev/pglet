-- A target list of several items is dropped whole.
-- @profile-lock
-- @setup
CREATE TABLE etl_ti (x INT, v INT);
INSERT INTO etl_ti VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v, 1 FROM etl_ti);
