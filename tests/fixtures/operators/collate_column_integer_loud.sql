-- Refused over no rows, when the statement is read: `42804`.
-- @profile-lock
-- @setup
CREATE TABLE w (id int PRIMARY KEY, v text);
CREATE TYPE mood AS ENUM ('ok');
-- @expect-error: collations are not supported by type integer
-- @test
SELECT id COLLATE "C" FROM w;
