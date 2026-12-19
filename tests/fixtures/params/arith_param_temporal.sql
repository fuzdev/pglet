-- `interval * unknown` and `interval / unknown` resolve to the `interval` by `double
-- precision` operators on 18.7, so each parameter is a `double precision` and the
-- result an `interval`.
-- @setup
CREATE TABLE apt (i INTERVAL);
INSERT INTO apt VALUES ('1 day 02:00:00');
-- @param $1 float8 2.5
-- @param $2 float8 4
-- @test
SELECT i * $1 AS times, i / $2 AS per FROM apt;
