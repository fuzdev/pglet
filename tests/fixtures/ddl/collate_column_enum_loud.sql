-- An enum has no collation: `42804`.
-- @profile-lock
-- @setup
CREATE TABLE w (id int PRIMARY KEY, v text);
CREATE TYPE mood AS ENUM ('ok');
-- @expect-error: collations are not supported by type mood
-- @test
CREATE TABLE t (v mood COLLATE "C");
