-- The alias hides the table's own name inside a `SET` subquery too.
-- @expect-error: invalid reference to FROM-clause entry for table "ss_t" (42P01)
-- @profile-lock
-- @setup
CREATE TABLE ss_t (id INT PRIMARY KEY, a INT, b INT);
CREATE TABLE ss_g (k INT, v INT);
INSERT INTO ss_t VALUES (1, 10, 0), (2, 20, 0), (3, 30, 0);
INSERT INTO ss_g VALUES (1, 100), (1, 101), (2, 200);
-- @test
UPDATE ss_t AS x SET b = (SELECT count(*) FROM ss_g WHERE ss_g.k = ss_t.id);
