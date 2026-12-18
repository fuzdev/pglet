-- A plain `CREATE UNIQUE INDEX` is not a constraint, so renaming it as one is `42704`.
-- @profile-lock
-- @setup
CREATE TABLE pu (a int);
CREATE UNIQUE INDEX pu_a ON pu (a);
-- @expect-error: constraint "pu_a" for table "pu" does not exist
-- @test
ALTER TABLE pu RENAME CONSTRAINT pu_a TO pu_b;
