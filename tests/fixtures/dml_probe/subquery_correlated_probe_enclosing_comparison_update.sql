-- The `UPDATE` spelling of `subquery_correlated_probe_enclosing_comparison_delete`, the
-- comparison an ordering one.
-- @profile-lock
-- @setup
CREATE TABLE su2_t (id INT PRIMARY KEY, v INT, hit BOOLEAN);
CREATE TABLE su2_c (a INT, w INT);
CREATE INDEX su2_c_a ON su2_c (a);
INSERT INTO su2_t VALUES (1, 10, false), (2, 20, false), (3, 30, false);
INSERT INTO su2_c VALUES (1, 11), (2, 19), (3, NULL);
-- @test
UPDATE su2_t SET hit = true WHERE EXISTS (SELECT 1 FROM su2_c WHERE su2_c.a = su2_t.id AND su2_c.w > su2_t.v) RETURNING id, hit;
