-- The `INSERT … SELECT` spelling of `with_read_entry_probe_default_leaf_delete_loud`.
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
WITH r AS (SELECT a FROM sp_c WHERE DEFAULT IS NULL AND sp_c.a = -1) INSERT INTO sp_dst SELECT id FROM sp_t WHERE NOT EXISTS (SELECT 1 FROM r);
