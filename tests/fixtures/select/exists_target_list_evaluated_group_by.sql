-- A call's argument types are decided as pglet evaluates it, so a list holding one
-- as a `GROUP BY` key, a clause 18.7 drops with the list, is evaluated, not dropped: `lower(integer)` is refused as 18.7 refuses it.
-- @expect-error: function lower(integer) does not exist
-- @profile-lock
-- @setup
CREATE TABLE etl_egb (x INT, v INT);
INSERT INTO etl_egb VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 1 FROM etl_egb GROUP BY lower(v));
