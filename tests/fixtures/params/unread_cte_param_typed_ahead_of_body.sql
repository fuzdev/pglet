-- The unread `WITH` query is analysed ahead of the body, so its `$1::int` types the
-- parameter and the body's `$1::text` casts the bound integer (`{integer}` on 18.7).
-- @param $1 int4 5
-- @test
WITH x AS (SELECT $1::int AS a) SELECT $1::text AS v;
