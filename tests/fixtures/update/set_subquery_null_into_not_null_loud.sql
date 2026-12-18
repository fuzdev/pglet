-- A `SET` subquery that finds no row assigns `NULL`, which a `NOT NULL` refuses.
-- @expect-error: null value in column "id" of relation "ss_t" violates not-null constraint (23502)
-- @profile-lock
-- @setup
CREATE TABLE ss_t (id INT PRIMARY KEY, a INT, b INT);
CREATE TABLE ss_g (k INT, v INT);
INSERT INTO ss_t VALUES (1, 10, 0), (2, 20, 0), (3, 30, 0);
INSERT INTO ss_g VALUES (1, 100), (1, 101), (2, 200);
-- @test
UPDATE ss_t SET id = (SELECT v FROM ss_g WHERE k = 99);
