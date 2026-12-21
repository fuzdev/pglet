-- @no-txn
-- Drives its own transaction, so it opts out of the harness's isolating wrapper (and
-- keeps its own DROP-first cleanup): the rows have to be committed before the block.
--
-- An early-stopped `EXISTS` reads a block's table lazily, merging its staged deletes,
-- replacements and inserts into the committed rows as it goes: each answer is the one
-- reading the whole merged table gives.
-- @setup
DROP TABLE IF EXISTS eflm_o;
DROP TABLE IF EXISTS eflm_g;
CREATE TABLE eflm_o (id INT);
CREATE TABLE eflm_g (k INT, v INT);
INSERT INTO eflm_o VALUES (1), (2), (3), (4), (5), (6), (7);
INSERT INTO eflm_g VALUES (1, 0), (2, 0), (3, 0), (4, 0), (7, 0);
BEGIN;
DELETE FROM eflm_g WHERE k = 2;
UPDATE eflm_g SET k = 5 WHERE k = 3;
DELETE FROM eflm_g WHERE k = 7;
INSERT INTO eflm_g VALUES (6, 0), (7, 1);
-- @test
SELECT o.id, EXISTS (SELECT 1 FROM eflm_g g WHERE g.k = o.id) AS present FROM eflm_o o ORDER BY o.id;
