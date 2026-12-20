-- A computed operand with no collation: `42804`.
-- @profile-lock
-- @setup
CREATE TABLE w (id int PRIMARY KEY);
INSERT INTO w VALUES (1);
-- @expect-error: collations are not supported by type bigint
-- @test
SELECT count(*) COLLATE "C" FROM w;
