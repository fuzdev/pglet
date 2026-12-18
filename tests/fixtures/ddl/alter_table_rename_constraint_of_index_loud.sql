-- An index is a relation the rename opens and finds no constraint on: `42704`, naming
-- the index as the table, as on 18.7.
-- @profile-lock
-- @setup
CREATE TABLE rcx (id int PRIMARY KEY);
-- @expect-error: constraint "rcx_pkey" for table "rcx_pkey" does not exist
-- @test
ALTER TABLE rcx_pkey RENAME CONSTRAINT rcx_pkey TO b;
