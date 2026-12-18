-- A correlated subquery reads the aliased target through its alias, over the child's
-- index on the accelerated build.
-- @profile-lock
-- @setup
CREATE TABLE dap (id INT PRIMARY KEY, v INT);
CREATE TABLE dac (k INT, w TEXT);
CREATE INDEX dac_k ON dac (k);
INSERT INTO dap VALUES (1, 1), (2, 2), (3, 3);
INSERT INTO dac VALUES (2, 'x');
-- @test
DELETE FROM dap AS p WHERE NOT EXISTS (SELECT 1 FROM dac WHERE dac.k = p.id) AND p.v < 3 RETURNING p.id;
