-- Renaming a column's `NOT NULL` is refused `0A000` here (`EDGES.md` row 338); 18.7 renames
-- it, so any error passes.
-- @setup
CREATE TABLE nn (a int NOT NULL);
-- @expect-error: ALTER TABLE … RENAME CONSTRAINT of a NOT NULL constraint is not supported
-- @test
ALTER TABLE nn RENAME CONSTRAINT nn_a_not_null TO nn_a_required;
