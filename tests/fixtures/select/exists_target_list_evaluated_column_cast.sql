-- A cast of a column is decided as pglet evaluates it, so a list holding one is
-- evaluated, not dropped: `integer` to `jsonb` is refused as 18.7 refuses it.
-- @expect-error: cannot cast type integer to jsonb
-- @profile-lock
-- @setup
CREATE TABLE etl_ecc (x INT, v INT);
INSERT INTO etl_ecc VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT v::jsonb FROM etl_ecc);
