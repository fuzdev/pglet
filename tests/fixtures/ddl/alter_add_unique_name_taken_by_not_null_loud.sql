-- The `UNIQUE` spelling of the `NOT NULL` name collision: `index_create`'s constraint
-- check reads the `NOT NULL`'s name too (`42710`).
-- @setup
CREATE TABLE aaunn (a INT NOT NULL, b INT);

-- @expect-error: constraint aaunn_a_not_null for relation aaunn already exists
-- @no-profile-lock: the @test is DDL — it takes no query plan, so index acceleration cannot change its outcome
-- @test
ALTER TABLE aaunn ADD CONSTRAINT aaunn_a_not_null UNIQUE (b);
