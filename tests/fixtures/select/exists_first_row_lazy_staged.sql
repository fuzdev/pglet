-- An early-stopped `EXISTS` over rows the harness's block staged: the scan and the
-- equality probe read lazily over the block's own rows, a key's rows deleted and a
-- residual only late rows pass. Each answer is the one reading every row gives.
-- @profile-lock
-- @setup
CREATE TABLE efls_o (id INT, w INT);
CREATE TABLE efls_g (k INT, v INT);
CREATE INDEX efls_g_k ON efls_g (k);
INSERT INTO efls_g SELECT i % 7, i FROM generate_series(1, 3000) AS s(i);
DELETE FROM efls_g WHERE k = 3;
INSERT INTO efls_o SELECT i, i + 2990 FROM generate_series(0, 9) AS s(i);
-- @test
SELECT o.id,
       EXISTS (SELECT 1 FROM efls_g g WHERE g.k = o.id AND g.v > 2990) AS late,
       NOT EXISTS (SELECT 1 FROM efls_g g WHERE g.k = o.id) AS absent,
       EXISTS (SELECT 1 FROM efls_g g WHERE g.v = o.w) AS scanned
FROM efls_o o ORDER BY o.id;
