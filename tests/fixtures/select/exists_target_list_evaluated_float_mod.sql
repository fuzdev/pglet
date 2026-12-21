-- pglet resolves arithmetic as it evaluates it, so only pairs 18.7 has an operator
-- for are dropped: `%` over `double precision` has none, and is refused as 18.7
-- refuses it.
-- @expect-error: operator does not exist: integer % double precision
-- @profile-lock
-- @setup
CREATE TABLE etl_efm (x INT, v INT, f FLOAT8);
INSERT INTO etl_efm VALUES (2, 0, 1.5), (1, 5, 2.5);
-- @test
SELECT EXISTS (SELECT v % f FROM etl_efm);
