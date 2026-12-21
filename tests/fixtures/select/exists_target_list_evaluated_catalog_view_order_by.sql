-- A catalog view's columns are bound as pglet reads them, so an `ORDER BY` key naming
-- one it does not know, beside a list it would drop, is evaluated, not dropped: the
-- missing column is refused as 18.7 refuses it.
-- @expect-error: column "etl_nosuch" does not exist
-- @profile-lock
-- @setup
CREATE TABLE etl_cvo (x INT, v INT);
INSERT INTO etl_cvo VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT relname FROM pg_class ORDER BY etl_nosuch);
