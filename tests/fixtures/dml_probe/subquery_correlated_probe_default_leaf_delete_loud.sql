-- A write's subquery probed by the target row must not starve a leaf refused only at
-- evaluation: `42601`, where the probe skipped every child and deleted both rows.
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
DELETE FROM sp_t WHERE NOT EXISTS (SELECT 1 FROM sp_c WHERE DEFAULT IS NULL AND sp_c.a = sp_t.id);
