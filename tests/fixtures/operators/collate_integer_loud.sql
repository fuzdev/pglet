-- An ordinal under `COLLATE` is an expression, and an integer has no collation: `42804`.
-- @profile-lock
-- @setup
CREATE TABLE w (id int PRIMARY KEY, v text);
CREATE TYPE mood AS ENUM ('ok');
-- @expect-error: collations are not supported by type integer
-- @test
SELECT v FROM w ORDER BY 1 COLLATE "C";
