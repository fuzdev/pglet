-- A call's argument types are decided as pglet evaluates it, so a list holding one
-- as a comparison's operand is evaluated, not dropped: `lower(integer)` is refused as 18.7 refuses it.
-- @expect-error: function lower(integer) does not exist
-- @profile-lock
-- @setup
CREATE TABLE etl_eco2 (x INT, v INT);
INSERT INTO etl_eco2 VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT lower(v) = lower(v) FROM etl_eco2);
