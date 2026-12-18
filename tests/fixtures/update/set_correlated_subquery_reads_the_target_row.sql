-- A correlated `SET` subquery keyed by the target row; no match is `NULL`.
-- @setup
CREATE TABLE ss_t (id INT PRIMARY KEY, a INT, b INT);
CREATE TABLE ss_g (k INT, v INT);
INSERT INTO ss_t VALUES (1, 10, 0), (2, 20, 0), (3, 30, 0);
INSERT INTO ss_g VALUES (1, 100), (1, 101), (2, 200);
-- @test
UPDATE ss_t SET a = (SELECT sum(v) FROM ss_g WHERE ss_g.k = ss_t.id), b = COALESCE((SELECT sum(v) FROM ss_g WHERE ss_g.k = ss_t.id), -1) RETURNING id, a, b;
