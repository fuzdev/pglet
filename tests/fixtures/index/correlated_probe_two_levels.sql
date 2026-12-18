-- A probe keyed from two levels out.
-- The nested level probes its index keyed by the enclosing row (`planner::correlation`'s
-- lifted probe); the answer must match the scan's and 18.7's.
-- @profile-lock
-- @setup
CREATE TABLE cp_o (id INT PRIMARY KEY, v INT, n NUMERIC, big INT8, label TEXT);
INSERT INTO cp_o VALUES
  (1, 10, 1.0, 1, 'a'),
  (2, 20, 1.5, 2, 'b'),
  (3, NULL, NULL, NULL, 'c'),
  (4, 40, 4, 4000000000, 'd'),
  (5, 50, 5, 5, 'e');
CREATE TABLE cp_g (id INT, oid INT, x INT, tag TEXT);
INSERT INTO cp_g VALUES
  (1, 1, 1, 'a'), (2, 1, 2, 'b'), (3, 2, 0, 'c'),
  (4, 4, 3, 'd'), (5, NULL, 4, NULL), (6, 5, NULL, 'e');
CREATE INDEX cp_g_oid ON cp_g (oid);
CREATE INDEX cp_g_tag ON cp_g (tag);
-- @test
SELECT id FROM cp_o o WHERE EXISTS (SELECT 1 FROM cp_g m WHERE m.x >= 0 AND EXISTS (SELECT 1 FROM cp_g h WHERE h.oid = o.id AND h.id <> m.id)) ORDER BY id;
