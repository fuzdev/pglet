-- `EXISTS` / `NOT EXISTS` keyed by an outer column, a NULL outer key and a NULL child key among them.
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
SELECT id, EXISTS (SELECT 1 FROM cp_g g WHERE g.oid = o.id) AS has, NOT EXISTS (SELECT 1 FROM cp_g g WHERE o.id = g.oid AND g.x > 1) AS none_big FROM cp_o o ORDER BY id;
