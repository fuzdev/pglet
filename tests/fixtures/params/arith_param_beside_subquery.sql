-- A scalar subquery beside the operator, and the operator inside one, type the
-- parameter as a column would (`{integer}` for each on 18.7).
-- @param $1 int4 5
-- @test
SELECT (SELECT 1) + $1 AS v, (SELECT $1 + 1) AS w;
