-- A write's subquery probed by the target row keeps its probe beside a comparison of
-- its own column with another of the target's, and deletes what 18.7 deletes.
-- @profile-lock
-- @setup
CREATE TABLE se_t (id INT PRIMARY KEY, v INT);
CREATE TABLE se_c (a INT, w BIGINT);
CREATE INDEX se_c_a ON se_c (a);
INSERT INTO se_t VALUES (1, 10), (2, 20), (3, NULL);
INSERT INTO se_c VALUES (1, 10), (2, 21), (3, NULL), (9, 20);
-- @test
DELETE FROM se_t WHERE EXISTS (SELECT 1 FROM se_c WHERE se_c.a = se_t.id AND se_c.w = se_t.v) RETURNING id;
