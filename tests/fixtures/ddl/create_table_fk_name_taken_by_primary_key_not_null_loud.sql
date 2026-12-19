-- A `PRIMARY KEY`'s column takes a `NOT NULL`, and its name, before a foreign key is
-- named, so a foreign key declared under that name is `42710`.
-- @setup
CREATE TABLE ctfnp (id INT PRIMARY KEY);

-- @expect-error: constraint ctfnn_a_not_null for relation ctfnn already exists
-- @no-profile-lock: the @test is DDL — it takes no query plan, so index acceleration cannot change its outcome
-- @test
CREATE TABLE ctfnn (a INT PRIMARY KEY, CONSTRAINT ctfnn_a_not_null FOREIGN KEY (a) REFERENCES ctfnp);
