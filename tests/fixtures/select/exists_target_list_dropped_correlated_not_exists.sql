-- `NOT EXISTS` drops the list the same way.
-- @profile-lock
-- @setup
CREATE TABLE etl_cn (x INT, v INT);
INSERT INTO etl_cn VALUES (2, 0), (1, 5);
CREATE TABLE etl_cn_o (x INT);
INSERT INTO etl_cn_o VALUES (1), (2), (3);
-- @test
SELECT x FROM etl_cn_o o WHERE NOT EXISTS (SELECT 10 / i.v FROM etl_cn i WHERE i.x = o.x) ORDER BY 1;
