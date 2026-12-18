-- A `SELECT` body after a data-modifying entry decides whether the write commits: its
-- probe keeps the failing leaf, so the statement is `42601` and the `DELETE` is undone,
-- where the probe answered no rows and the delete committed.
-- @profile-lock
-- @expect-error: DEFAULT is not allowed in this context
-- @setup
CREATE TABLE sp_t (id INT PRIMARY KEY, v TEXT);
CREATE TABLE sp_c (a INT, w TEXT);
CREATE INDEX sp_c_a ON sp_c (a);
CREATE TABLE sp_dst (id INT);
INSERT INTO sp_t VALUES (1, 'x'), (2, 'y');
INSERT INTO sp_c VALUES (100, 'z');
-- @test
WITH d AS (DELETE FROM sp_t RETURNING id) SELECT * FROM sp_c WHERE DEFAULT IS NULL AND sp_c.a = -1;
