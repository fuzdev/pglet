-- @no-txn
-- An index rename taken back with its block: the old name stands again.
-- @setup
DROP TABLE IF EXISTS ri_rb;
CREATE TABLE ri_rb (a int UNIQUE);
CREATE INDEX ri_rb_lower ON ri_rb (a) WHERE a > 0;
BEGIN;
ALTER INDEX ri_rb_lower RENAME TO ri_rb_positive;
ALTER INDEX ri_rb_a_key RENAME TO ri_rb_a_unique;
ROLLBACK;
-- @test
SELECT indexname FROM pg_indexes WHERE tablename = 'ri_rb' ORDER BY 1;
