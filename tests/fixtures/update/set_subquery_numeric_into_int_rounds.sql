-- A `SET` subquery's value takes the assignment cast to the column's type.
-- @profile-lock
-- @setup
CREATE TABLE ss_t (id INT PRIMARY KEY, a INT, b INT);
CREATE TABLE ss_g (k INT, v INT);
INSERT INTO ss_t VALUES (1, 10, 0), (2, 20, 0), (3, 30, 0);
INSERT INTO ss_g VALUES (1, 100), (1, 101), (2, 200);
-- @test
UPDATE ss_t SET b = (SELECT 2.6::numeric) WHERE id = 1 RETURNING id, b;
