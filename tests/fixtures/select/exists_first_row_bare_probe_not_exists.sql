-- A correlated `NOT EXISTS` over a bare equality probe, the whole `WHERE` its key:
-- nothing is evaluated over the probe's rows, so it reads to its first. Keys with many
-- rows, a key whose rows were deleted, and keys never written each answer as reading
-- every row does.
-- @profile-lock
-- @setup
CREATE TABLE efbp_o (id INT);
CREATE TABLE efbp_g (k INT, v INT);
CREATE INDEX efbp_g_k ON efbp_g (k);
INSERT INTO efbp_g SELECT i % 5, i FROM generate_series(1, 2000) AS s(i);
DELETE FROM efbp_g WHERE k = 2;
INSERT INTO efbp_o SELECT i FROM generate_series(0, 7) AS s(i);
-- @test
SELECT o.id FROM efbp_o o WHERE NOT EXISTS (SELECT 1 FROM efbp_g g WHERE g.k = o.id) ORDER BY o.id;
