-- 18.7 drops the list and answers `t`. pglet evaluates a list holding a function
-- call, whose argument types plan time leaves to evaluation, so `10 / 0` raises
-- (`EDGES.md` row 320).
-- @expect-error: division by zero
-- @profile-lock
-- @setup
CREATE TABLE etl_vo (x INT, v INT);
INSERT INTO etl_vo VALUES (2, 0), (1, 5);
-- @test
SELECT EXISTS (SELECT 10 / v, random() FROM etl_vo);
