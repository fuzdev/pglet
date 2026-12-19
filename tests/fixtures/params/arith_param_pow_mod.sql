-- `^` has only `float8` and `numeric` forms: beside an integer the parameter is
-- `double precision`; `%` keeps an integer's type, and a `numeric`'s.
-- @setup
CREATE TABLE app (i INT, n NUMERIC);
INSERT INTO app VALUES (3, 1.5);
-- @param $1 float8 2
-- @param $2 numeric 0.4
-- @param $3 int4 2
-- @test
SELECT i ^ $1 AS p, n % $2 AS q, i % $3 AS r FROM app;
