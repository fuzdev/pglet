-- A `SET` subquery over the target table reads the statement's snapshot: every row
-- gets the sum of the old values, not one moved by an earlier row's write.
-- @setup
CREATE TABLE ss_t (id INT PRIMARY KEY, a INT, b INT);
CREATE TABLE ss_g (k INT, v INT);
INSERT INTO ss_t VALUES (1, 10, 0), (2, 20, 0), (3, 30, 0);
INSERT INTO ss_g VALUES (1, 100), (1, 101), (2, 200);
-- @test
UPDATE ss_t SET a = (SELECT sum(a) FROM ss_t) RETURNING id, a;
