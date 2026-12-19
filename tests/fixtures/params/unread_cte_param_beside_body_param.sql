-- An unread `WITH` query's `$2` beside the body's `$1`: both counted, each typed from
-- its own cast (`{text,integer}` on 18.7).
-- @param $1 text q
-- @param $2 int4 7
-- @test
WITH x AS (SELECT $2::int AS a) SELECT $1::text AS v;
