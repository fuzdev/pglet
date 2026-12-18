-- A `WITH` whose write reads an entry probed with a residual that cannot fail keeps the
-- probe, and deletes what 18.7 deletes.
-- @profile-lock
-- @setup
CREATE TABLE sp_t (id INT PRIMARY KEY, v TEXT);
CREATE TABLE sp_c (a INT, w TEXT);
CREATE INDEX sp_c_a ON sp_c (a);
CREATE TABLE sp_dst (id INT);
INSERT INTO sp_t VALUES (1, 'x'), (2, 'y');
INSERT INTO sp_c VALUES (100, 'z'), (1, 'w');
-- @test
WITH r AS (SELECT a FROM sp_c WHERE sp_c.a = 1 AND sp_c.w IS NOT NULL) DELETE FROM sp_t WHERE NOT EXISTS (SELECT 1 FROM r WHERE r.a = sp_t.id) RETURNING id;
