-- A hashed `IN` set over `boolean`, `bytea`, `date`, `time` and `timestamptz`, each
-- probed once per outer row.
-- @setup
CREATE TABLE hm (n INT, b BOOLEAN, y BYTEA, d DATE, tm TIME, ts TIMESTAMPTZ);
INSERT INTO hm SELECT g, g % 2 = 0, ('\x0' || g)::bytea, DATE '2026-12-01' + g, TIME '10:00' + g * INTERVAL '1 minute', TIMESTAMPTZ '2026-12-18 00:00+00' + g * INTERVAL '1 hour' FROM generate_series(1, 6) g;
-- @test
SELECT n FROM hm
WHERE b IN (SELECT b FROM hm)
  AND y IN (SELECT y FROM hm WHERE n <> 4)
  AND d IN (SELECT d FROM hm WHERE n > 1)
  AND tm IN (SELECT tm FROM hm)
  AND ts IN (SELECT ts FROM hm WHERE n < 6)
ORDER BY n;
