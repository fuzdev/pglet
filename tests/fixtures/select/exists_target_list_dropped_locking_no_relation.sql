-- A row-locking clause over no relation locks nothing, so 18.7 still simplifies.
-- @profile-lock
-- @setup
CREATE TABLE etl_lnr (x INT, v INT);
INSERT INTO etl_lnr VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / x FROM generate_series(0, 1) AS g(x) FOR UPDATE);
