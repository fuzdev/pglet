-- A bound parameter is no enclosing reference: the sub-plan runs once.
-- @param $1 int4 3
-- @test
SELECT count(DISTINCT r) AS draws FROM (SELECT (SELECT random() + $1::int * 0) AS r FROM generate_series(1, 4) g) s;
