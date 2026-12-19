-- `ADD COLUMN`'s own `NOT NULL` takes its name before the column's constraints are
-- named (`ATExecAddColumn` runs ahead of both later passes), so an inline CHECK
-- declared under that name is `42710`.
-- @setup
CREATE TABLE accnn (a INT);

-- @expect-error: constraint accnn_d_not_null for relation accnn already exists
-- @no-profile-lock: the @test is DDL — it takes no query plan, so index acceleration cannot change its outcome
-- @test
ALTER TABLE accnn ADD COLUMN d INT NOT NULL DEFAULT 0 CONSTRAINT accnn_d_not_null CHECK (d >= 0);
