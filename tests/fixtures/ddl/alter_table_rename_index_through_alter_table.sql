-- `ALTER TABLE` over an index renames the index, as `ALTER INDEX` does: 18.7's `RenameRelation`
-- takes either statement over either kind.
-- @setup
CREATE TABLE ri (a int);
CREATE INDEX ri_a ON ri (a);
-- @test
ALTER TABLE ri_a RENAME TO ri_b;
SELECT indexname FROM pg_indexes WHERE tablename = 'ri' ORDER BY 1;
