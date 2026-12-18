-- A renamed `CREATE UNIQUE INDEX` is still enforced, under the new name.
-- @profile-lock
-- @expect-message
-- @setup
CREATE TABLE pu (a int);
CREATE UNIQUE INDEX pu_a ON pu (a);
INSERT INTO pu VALUES (1);
-- @expect-error: duplicate key value violates unique constraint "pu_b"
-- @test
ALTER INDEX pu_a RENAME TO pu_b;
INSERT INTO pu VALUES (1);
