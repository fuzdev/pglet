-- A `$N` only an unread `WITH` query holds is the statement's, typed from its cast:
-- 18.7 analyses every `WITH` query whether or not the statement reads it. Before, the
-- statement took no parameter and the `Bind` was `08P01`.
-- @param $1 int4 5
-- @test
WITH x AS (SELECT $1::int AS a) SELECT 1 AS v;
