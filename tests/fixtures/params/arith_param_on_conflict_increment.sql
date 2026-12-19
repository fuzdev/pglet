-- The `ON CONFLICT … DO UPDATE SET n = excluded.n + $1` spelling types it too.
-- @setup
CREATE TABLE apo (id INT PRIMARY KEY, n BIGINT);
INSERT INTO apo VALUES (1, 10);
-- @param $1 int8 5
-- @test
INSERT INTO apo VALUES (1, 1) ON CONFLICT (id) DO UPDATE SET n = apo.n + $1 RETURNING n;
