-- At `CREATE TABLE` each `NOT NULL` is named after the CHECKs and before the indexes, so
-- a `UNIQUE` declared under a `NOT NULL`'s name is `42710` (a CHECK of that name is
-- accepted, the `NOT NULL` stepping aside: `EDGES.md` row 290).
-- @expect-error: constraint ctunn_a_not_null for relation ctunn already exists
-- @no-profile-lock: the @test is DDL — it takes no query plan, so index acceleration cannot change its outcome
-- @test
CREATE TABLE ctunn (a INT NOT NULL, CONSTRAINT ctunn_a_not_null UNIQUE (a));
