-- A cast of a column in `ORDER BY`, a clause 18.7 drops with the list, is evaluated
-- too: `integer` to `date` is refused as 18.7 refuses it.
-- @expect-error: cannot cast type integer to date
-- @profile-lock
-- @setup
CREATE TABLE etl_eco (x INT, v INT);
INSERT INTO etl_eco VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 1 FROM etl_eco ORDER BY v::date);
