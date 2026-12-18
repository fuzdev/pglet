-- An `ALTER INDEX` operation other than `RENAME TO` is refused `0A000` here; 18.7 sets the
-- storage parameter, so any error passes.
-- @profile-lock
-- @setup
CREATE TABLE ri (a int);
CREATE INDEX ri_a ON ri (a);
-- @expect-error: ALTER INDEX is supported only as RENAME TO
-- @test
ALTER INDEX ri_a SET (fillfactor = 50);
