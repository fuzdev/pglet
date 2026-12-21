-- A function's argument types are decided as pglet evaluates the call, so a list
-- holding one is evaluated, not dropped: `lower(integer)` is refused as 18.7 refuses
-- it in parse analysis.
-- @expect-error: function lower(integer) does not exist
-- @profile-lock
-- @setup
CREATE TABLE etl_efa (x INT, v INT);
INSERT INTO etl_efa VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT lower(v) FROM etl_efa);
