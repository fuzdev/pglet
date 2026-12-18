-- `EXISTS` and `IN` subqueries in a `SET` right-hand side.
-- @setup
CREATE TABLE ss_t (id INT PRIMARY KEY, a INT, b INT);
CREATE TABLE ss_g (k INT, v INT);
INSERT INTO ss_t VALUES (1, 10, 0), (2, 20, 0), (3, 30, 0);
INSERT INTO ss_g VALUES (1, 100), (1, 101), (2, 200);
-- @test
UPDATE ss_t SET a = CASE WHEN EXISTS (SELECT 1 FROM ss_g WHERE ss_g.k = ss_t.id) THEN 1 ELSE 2 END, b = CASE WHEN id IN (SELECT k FROM ss_g) THEN 1 ELSE 2 END RETURNING id, a, b;
