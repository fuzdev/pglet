-- A subquery nested in a `SET` subquery reads the target row two levels out.
-- @setup
CREATE TABLE ss_t (id INT PRIMARY KEY, a INT, b INT);
CREATE TABLE ss_g (k INT, v INT);
INSERT INTO ss_t VALUES (1, 10, 0), (2, 20, 0), (3, 30, 0);
INSERT INTO ss_g VALUES (1, 100), (1, 101), (2, 200);
-- @test
UPDATE ss_t SET b = (SELECT count(*) FROM ss_g WHERE ss_g.v > (SELECT min(v) FROM ss_g g2 WHERE g2.k = ss_t.id)) RETURNING id, b;
