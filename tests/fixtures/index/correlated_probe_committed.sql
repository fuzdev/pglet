-- @no-txn
-- Over committed rows, outside the harness's block.
-- The nested level probes its index keyed by the enclosing row (`planner::correlation`'s
-- lifted probe); the answer must match the scan's and 18.7's.
-- @profile-lock
-- @setup
DROP TABLE IF EXISTS cpc_g;
DROP TABLE IF EXISTS cpc_o;
CREATE TABLE cpc_o (id INT PRIMARY KEY, v INT, n NUMERIC, big INT8, label TEXT);
INSERT INTO cpc_o VALUES
  (1, 10, 1.0, 1, 'a'),
  (2, 20, 1.5, 2, 'b'),
  (3, NULL, NULL, NULL, 'c'),
  (4, 40, 4, 4000000000, 'd'),
  (5, 50, 5, 5, 'e');
CREATE TABLE cpc_g (id INT, oid INT, x INT, tag TEXT);
INSERT INTO cpc_g VALUES
  (1, 1, 1, 'a'), (2, 1, 2, 'b'), (3, 2, 0, 'c'),
  (4, 4, 3, 'd'), (5, NULL, 4, NULL), (6, 5, NULL, 'e');
CREATE INDEX cpc_g_oid ON cpc_g (oid);
CREATE INDEX cpc_g_tag ON cpc_g (tag);
-- @test
SELECT id, (SELECT count(*) FROM cpc_g g WHERE g.oid = o.id) AS n FROM cpc_o o ORDER BY id;
