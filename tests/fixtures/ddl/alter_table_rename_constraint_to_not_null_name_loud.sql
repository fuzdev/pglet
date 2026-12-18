-- A `CHECK` renamed onto the name a column's `NOT NULL` holds is `42710`.
-- @setup
CREATE TABLE nn (a int NOT NULL, b int CHECK (b > 0));
-- @expect-error: constraint "nn_a_not_null" for relation "nn" already exists
-- @test
ALTER TABLE nn RENAME CONSTRAINT nn_b_check TO nn_a_not_null;
