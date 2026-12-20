-- An unquoted `C` folds to `c`, which names no collation: `42704`.
-- @profile-lock
-- @setup
CREATE TABLE w (id int PRIMARY KEY, v text);
CREATE TYPE mood AS ENUM ('ok');
-- @expect-error: collation "c" for encoding "UTF8" does not exist
-- @test
CREATE TABLE t (v text COLLATE C);
