-- A column's `NOT NULL` holds a constraint name (`<table>_<column>_not_null`), so
-- `ADD CONSTRAINT` of that name is `42710` whatever the new constraint's kind. A gate
-- that read only the CHECK, FK and index names would accept it.
-- @setup
CREATE TABLE aacnn (a INT NOT NULL, b INT);

-- @expect-error: constraint aacnn_a_not_null for relation aacnn already exists
-- @no-profile-lock: the @test is DDL — it takes no query plan, so index acceleration cannot change its outcome
-- @test
ALTER TABLE aacnn ADD CONSTRAINT aacnn_a_not_null CHECK (b > 0);
