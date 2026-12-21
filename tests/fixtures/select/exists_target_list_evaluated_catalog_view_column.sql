-- A catalog view's columns are bound as pglet reads them, so a list naming one it
-- does not know is evaluated, not dropped: the missing column is refused as 18.7
-- refuses it.
-- @expect-error: column "etl_nosuch" does not exist
-- @profile-lock
-- @setup
CREATE TABLE etl_ecv (x INT, v INT);
INSERT INTO etl_ecv VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT etl_nosuch FROM pg_class);
