-- A sequence holds no constraint: 18.7 refuses the relation's kind (`42809`) before it
-- looks for one, with `IF EXISTS` too.
-- @setup
CREATE SEQUENCE rcs;
-- @test
ALTER TABLE rcs RENAME CONSTRAINT a TO b;
