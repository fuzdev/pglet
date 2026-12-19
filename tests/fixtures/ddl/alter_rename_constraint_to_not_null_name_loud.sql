-- `RENAME CONSTRAINT` to a column's `NOT NULL` name is `42710` (`RenameConstraintById`).
-- @setup
CREATE TABLE arcnn (a INT NOT NULL, b INT, CONSTRAINT arcnn_ck CHECK (b > 0));

-- @expect-error: constraint arcnn_a_not_null for relation arcnn already exists
-- @no-profile-lock: the @test is DDL — it takes no query plan, so index acceleration cannot change its outcome
-- @test
ALTER TABLE arcnn RENAME CONSTRAINT arcnn_ck TO arcnn_a_not_null;
