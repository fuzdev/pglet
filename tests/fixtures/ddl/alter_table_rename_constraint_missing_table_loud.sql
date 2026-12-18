-- Without `IF EXISTS`, a missing table is `42P01`.
-- @expect-error: relation "nosuch" does not exist
-- @test
ALTER TABLE nosuch RENAME CONSTRAINT a TO b;
