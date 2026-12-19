-- A `WITH` query read only by another unread one still holds its parameter: `x` inlines
-- into `y`, which nothing reads, and `$1` is `integer`.
-- @param $1 int4 5
-- @test
WITH x AS (SELECT $1::int AS a), y AS (SELECT a FROM x) SELECT 1 AS v;
