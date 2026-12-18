-- @no-txn
-- A constraint rename taken back with its block: the old names stand again.
-- @setup
DROP TABLE IF EXISTS rk_rb;
CREATE TABLE rk_rb (id int PRIMARY KEY, n int CHECK (n > 0));
BEGIN;
ALTER TABLE rk_rb RENAME CONSTRAINT rk_rb_pkey TO rk_rb_key;
ALTER TABLE rk_rb RENAME CONSTRAINT rk_rb_n_check TO rk_rb_positive;
ROLLBACK;
-- @test
SELECT c.conname FROM pg_constraint c JOIN pg_class t ON t.oid = c.conrelid WHERE t.relname = 'rk_rb' AND c.contype <> 'n' ORDER BY 1;
