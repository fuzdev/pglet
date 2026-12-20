-- A type with no collation refuses the clause: `42804`.
-- @profile-lock
-- @setup
CREATE TABLE w (id int PRIMARY KEY, v text);
CREATE TYPE mood AS ENUM ('ok');
-- @expect-error: collations are not supported by type integer
-- @test
CREATE TABLE t (v int COLLATE "C");
