-- `UPDATE … FROM`: an `EXISTS` in the joined `WHERE` reads the target and the source.
-- @setup
CREATE TABLE ss_t (id INT PRIMARY KEY, a INT, b INT);
CREATE TABLE ss_g (k INT, v INT);
INSERT INTO ss_t VALUES (1, 10, 0), (2, 20, 0), (3, 30, 0);
INSERT INTO ss_g VALUES (1, 100), (1, 101), (2, 200);
-- @test
UPDATE ss_t SET b = ss_g.v FROM ss_g WHERE ss_g.k = ss_t.id AND ss_g.v IN (100, 200) AND EXISTS (SELECT 1 FROM ss_g g2 WHERE g2.k = ss_t.id AND g2.v > ss_g.v - 1) RETURNING ss_t.id, ss_t.b;
