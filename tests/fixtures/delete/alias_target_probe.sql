-- A key through the alias probes the target's primary key; the probe narrows and the
-- whole `WHERE` decides, on both builds.
-- @profile-lock
-- @setup
CREATE TABLE dpk (id INT PRIMARY KEY, v TEXT);
INSERT INTO dpk VALUES (1, 'a'), (2, 'b'), (3, 'c');
-- @test
DELETE FROM dpk AS d WHERE d.id = 2 AND d.v IS NOT NULL RETURNING d.id, d.v;
