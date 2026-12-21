-- An `UPDATE` under `WHERE NOT EXISTS` updates the rows with no match.
-- @profile-lock
-- @setup
CREATE TABLE etl_upd (x INT, v INT);
INSERT INTO etl_upd VALUES (2, 0), (1, 5);
CREATE TABLE etl_upd_o (x INT);
INSERT INTO etl_upd_o VALUES (1), (2), (3);
-- @test
UPDATE etl_upd_o o SET x = x + 10 WHERE NOT EXISTS (SELECT 10 / i.v FROM etl_upd i WHERE i.x = o.x) RETURNING x;
