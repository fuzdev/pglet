-- A `LIMIT $1` bound to 0 is not dropped either: `f` on 18.7, `22012` here as for a
-- written `LIMIT 0` (`EDGES.md` row 320); dropping it would answer `t`.
-- @expect-error: division by zero
-- @profile-lock
-- @param $1 int8 0
-- @setup
CREATE TABLE etl_lpz (x INT, v INT);
INSERT INTO etl_lpz VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v FROM etl_lpz LIMIT $1);
