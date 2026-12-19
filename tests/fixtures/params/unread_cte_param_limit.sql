-- A `LIMIT $1` in an unread `WITH` query types it `bigint`, as 18.7 does.
-- @setup
CREATE TABLE ucl (a INT);
-- @param $1 int8 3
-- @test
WITH x AS (SELECT a FROM ucl LIMIT $1) SELECT 1 AS v;
