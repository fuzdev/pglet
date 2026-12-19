-- A `date`, `timestamptz`, `timestamp` or `time` less an unknown is the operand less
-- one of its own type on 18.7: an `integer` count of days, or an `interval`. Both of
-- pglet's walks declared the operand's own type (`EDGES.md` row 54).
-- @setup
CREATE TABLE uot (d DATE, ts TIMESTAMPTZ, tsn TIMESTAMP, tm TIME);
INSERT INTO uot VALUES ('2026-01-02', '2026-01-02 03:04:05+00', '2026-01-02 03:04:05', '10:00');
-- @test
SELECT d - NULL AS a, NULL - d AS b, ts - NULL AS c, tsn - NULL AS e, NULL - tm AS f FROM uot;
