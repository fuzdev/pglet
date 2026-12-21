-- A call's argument types are decided as pglet evaluates it, so a list holding one
-- under an alias is evaluated, not dropped: `lower(integer)` is refused as 18.7 refuses it.
-- @expect-error: function lower(integer) does not exist
-- @profile-lock
-- @setup
CREATE TABLE etl_eal (x INT, v INT);
INSERT INTO etl_eal VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT lower(v) AS q FROM etl_eal);
