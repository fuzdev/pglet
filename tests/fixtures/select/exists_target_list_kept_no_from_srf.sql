-- A set-returning `unnest` keeps the list: its rows are the sub-select's.
-- @expect-error: division by zero
-- @profile-lock
-- @setup
CREATE TABLE etl_ksrf (x INT, v INT);
INSERT INTO etl_ksrf VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT unnest(ARRAY[10 / 0]));
