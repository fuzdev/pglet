-- A correlated `NOT EXISTS` over an unindexed relation whose filter cannot fail stops
-- at its first match; a row with no match reads every row and keeps the outer row.
-- @setup
CREATE TABLE efn_o (id INT);
CREATE TABLE efn_g (k INT, v INT);
INSERT INTO efn_o VALUES (1), (2), (3), (4);
INSERT INTO efn_g VALUES (1, 5), (1, 0), (2, NULL), (3, 7), (3, 8), (1, 9);
-- @test
SELECT o.id FROM efn_o o WHERE NOT EXISTS (SELECT 1 FROM efn_g g WHERE g.k = o.id AND g.v IS NOT NULL) ORDER BY o.id;
