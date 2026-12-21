-- @no-txn
-- Reads committed rows outside a block, so it opts out of the harness's isolating
-- wrapper (and keeps its own DROP-first cleanup).
--
-- An early-stopped `EXISTS` reads its input lazily: a scan to its first passing row,
-- an equality probe's rows fetched one at a time. Over a table of several pages, with
-- a key's rows deleted and a residual only late rows pass, each answer is the one
-- reading every row gives.
-- @profile-lock
-- @setup
DROP TABLE IF EXISTS eflc_o;
DROP TABLE IF EXISTS eflc_g;
CREATE TABLE eflc_o (id INT, w INT);
CREATE TABLE eflc_g (k INT, v INT);
CREATE INDEX eflc_g_k ON eflc_g (k);
INSERT INTO eflc_g SELECT i % 7, i FROM generate_series(1, 3000) AS s(i);
DELETE FROM eflc_g WHERE k = 3;
INSERT INTO eflc_o SELECT i, i + 2990 FROM generate_series(0, 9) AS s(i);
-- @test
SELECT o.id,
       EXISTS (SELECT 1 FROM eflc_g g WHERE g.k = o.id AND g.v > 2990) AS late,
       NOT EXISTS (SELECT 1 FROM eflc_g g WHERE g.k = o.id) AS absent,
       EXISTS (SELECT 1 FROM eflc_g g WHERE g.v = o.w) AS scanned
FROM eflc_o o ORDER BY o.id;
