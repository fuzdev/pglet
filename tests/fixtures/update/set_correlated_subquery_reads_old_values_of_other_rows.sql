-- Each row reads another row's old value: a row-at-a-time write would feed row 1's new
-- value to row 3.
-- @setup
CREATE TABLE ss_t (id INT PRIMARY KEY, a INT, b INT);
CREATE TABLE ss_g (k INT, v INT);
INSERT INTO ss_t VALUES (1, 10, 0), (2, 20, 0), (3, 30, 0);
INSERT INTO ss_g VALUES (1, 100), (1, 101), (2, 200);
-- @test
UPDATE ss_t SET a = a + (SELECT a FROM ss_t t2 WHERE t2.id = ss_t.id % 3 + 1) RETURNING id, a;
