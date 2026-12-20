-- A second clause is `42601`.
-- @profile-lock
-- @setup
CREATE TABLE w (id int PRIMARY KEY, v text);
CREATE TYPE mood AS ENUM ('ok');
-- @expect-error: multiple COLLATE clauses not allowed
-- @test
CREATE TABLE t (v text COLLATE "C" NOT NULL COLLATE "C");
