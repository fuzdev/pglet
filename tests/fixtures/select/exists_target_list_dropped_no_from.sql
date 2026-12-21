-- A no-`FROM` sub-select's one row is its target list, dropped: it has a row.
-- @profile-lock
-- @setup
CREATE TABLE etl_nf (x INT, v INT);
INSERT INTO etl_nf VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / 0);
