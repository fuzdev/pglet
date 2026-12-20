-- A correlated `EXISTS` whose filter compares a column with a bound parameter, in the
-- select list, so `NOT` and the bare form are both read per row.
-- @param $1 int4 2
-- @setup
CREATE TABLE efp_o (id INT);
CREATE TABLE efp_g (k INT, v INT);
INSERT INTO efp_o VALUES (1), (2), (3);
INSERT INTO efp_g VALUES (1, 2), (1, 3), (2, 1), (2, 2), (3, 1);
-- @test
SELECT o.id, EXISTS (SELECT 1 FROM efp_g g WHERE g.k = o.id AND g.v = $1) AS e, NOT EXISTS (SELECT 1 FROM efp_g g WHERE g.k = o.id AND g.v > $1) AS ne FROM efp_o o ORDER BY o.id;
