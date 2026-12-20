-- A correlated `EXISTS` whose filter cannot fail stops at its first match: the
-- cell-grant shape, probed on the key with a residual of column comparisons, over
-- several grants per cell. The answer is the one a whole evaluation gives.
-- @profile-lock
-- @setup
CREATE TABLE efc_cell (id INT, kind TEXT);
CREATE TABLE efc_grant (cell_id INT, role TEXT, level INT);
CREATE INDEX efc_grant_cell ON efc_grant (cell_id);
INSERT INTO efc_cell VALUES (1, 'a'), (2, 'b'), (3, 'c'), (4, 'd');
INSERT INTO efc_grant VALUES (1, 'reader', 1), (1, 'writer', 2), (1, 'reader', 3), (2, 'writer', 1), (2, 'writer', 2), (4, NULL, 5);
-- @test
SELECT c.id FROM efc_cell c WHERE EXISTS (SELECT 1 FROM efc_grant g WHERE g.cell_id = c.id AND g.role = 'writer' AND g.level >= 1) ORDER BY c.id;
