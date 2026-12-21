-- A `regclass` literal is resolved as pglet evaluates it, so a list holding one is
-- evaluated, not dropped: a missing relation is refused as 18.7 refuses it.
-- @expect-error: relation "etl_missing" does not exist
-- @profile-lock
-- @setup
CREATE TABLE etl_erc (x INT, v INT);
INSERT INTO etl_erc VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 'etl_missing'::regclass FROM etl_erc);
