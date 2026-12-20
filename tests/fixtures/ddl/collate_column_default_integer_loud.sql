-- Naming `"default"` is still naming one: `42804`.
-- @profile-lock
-- @setup
CREATE TABLE w (id int PRIMARY KEY, v text);
CREATE TYPE mood AS ENUM ('ok');
-- @expect-error: collations are not supported by type integer
-- @test
ALTER TABLE w ADD COLUMN n int COLLATE "default";
