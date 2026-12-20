-- @no-txn
-- `@>` over gin(data) whose object keys and strings pass 125 bytes, the length
-- `jsonb_ops` and pglet both hash a token past: strings at the bound and over it, two
-- long strings that differ only in their last character, a string past a B+tree page
-- (once `54000` here), a long object key, and a multi-byte string whose bytes pass the
-- bound where its characters don't. Rows land before and after the index is built.
--
-- `@no-txn` so the probes read the index's stored keys: inside the harness's transaction
-- a probe rescans the rows instead.
-- @profile-lock
-- @setup
DROP TABLE IF EXISTS gin_long CASCADE;
CREATE TABLE gin_long (id int4, data jsonb);
INSERT INTO gin_long VALUES
  (1, jsonb_build_object('s', lpad('', 125, 'x'))),
  (2, jsonb_build_object('s', lpad('', 126, 'x'))),
  (3, jsonb_build_object('s', lpad('', 2000, 'x') || 'a')),
  (4, jsonb_build_object('s', lpad('', 5000, 'x')));
CREATE INDEX gin_long_idx ON gin_long USING gin(data);
INSERT INTO gin_long VALUES
  (5, jsonb_build_object('s', lpad('', 2000, 'x') || 'b')),
  (6, jsonb_build_object('s', lpad('', 2000, 'x') || 'a')),
  (7, jsonb_build_object(lpad('', 300, 'k'), 'v')),
  (8, jsonb_build_object('s', lpad('', 63, 'é')));
DELETE FROM gin_long WHERE id = 3;
-- @test
SELECT 125 AS probe, id FROM gin_long WHERE data @> jsonb_build_object('s', lpad('', 125, 'x'))
UNION ALL
SELECT 126, id FROM gin_long WHERE data @> jsonb_build_object('s', lpad('', 126, 'x'))
UNION ALL
SELECT 2001, id FROM gin_long WHERE data @> jsonb_build_object('s', lpad('', 2000, 'x') || 'a')
UNION ALL
SELECT 5000, id FROM gin_long WHERE data @> jsonb_build_object('s', lpad('', 5000, 'x'))
UNION ALL
SELECT 300, id FROM gin_long WHERE data @> jsonb_build_object(lpad('', 300, 'k'), 'v')
UNION ALL
SELECT 63, id FROM gin_long WHERE data @> jsonb_build_object('s', lpad('', 63, 'é'))
UNION ALL
SELECT 0, id FROM gin_long WHERE data @> jsonb_build_object('s', lpad('', 126, 'y'))
ORDER BY probe, id;
