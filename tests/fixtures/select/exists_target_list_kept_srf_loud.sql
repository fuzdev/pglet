-- A set-returning `unnest` keeps the list (18.7's `hasTargetSRFs`): an empty array
-- yields no row, so 18.7 answers `f`. pglet refuses `unnest` in a projection over a
-- `FROM` (`0A000`), loud; dropping the list would answer `t`.
-- @expect-error: set-returning unnest in a FROM projection
-- @profile-lock
-- @setup
CREATE TABLE etl_ksl (x INT, v INT);
INSERT INTO etl_ksl VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT unnest('{}'::int[]) FROM etl_ksl);
