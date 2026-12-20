-- A write's correlated `NOT EXISTS` whose filter cannot fail: stopping at the first
-- match deletes the rows a whole evaluation deletes.
-- @setup
CREATE TABLE efd_o (id INT);
CREATE TABLE efd_g (k INT, v INT);
INSERT INTO efd_o VALUES (1), (2), (3), (4);
INSERT INTO efd_g VALUES (2, 1), (2, 2), (4, 1), (2, 3);
-- @test
DELETE FROM efd_o WHERE NOT EXISTS (SELECT 1 FROM efd_g g WHERE g.k = efd_o.id) RETURNING id;
