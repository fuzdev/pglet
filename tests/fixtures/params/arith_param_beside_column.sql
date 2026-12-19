-- Beside a column the parameter takes the column's type: `integer`, `bigint`,
-- `numeric`, `double precision` (18.7's `{integer,bigint,numeric,double precision}`).
-- @setup
CREATE TABLE apc (a INT, b BIGINT, n NUMERIC, f FLOAT8);
INSERT INTO apc VALUES (2, 3, 1.5, 2.5);
-- @param $1 int4 7
-- @param $2 int8 9000000000
-- @param $3 numeric 0.25
-- @param $4 float8 0.5
-- @test
SELECT a + $1 AS a, b - $2 AS b, n * $3 AS n, f / $4 AS f FROM apc;
