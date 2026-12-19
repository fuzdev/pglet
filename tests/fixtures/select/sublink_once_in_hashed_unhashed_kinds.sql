-- A set of a kind the hash does not take — `numeric`, `float8` — is scanned, with each
-- comparison's own equality: `1.0 = 1`, and a float against an integer.
-- @test
SELECT g FROM generate_series(1, 5) g WHERE g IN (SELECT x FROM (VALUES (1.0), (3.00)) v(x)) OR g::float8 IN (SELECT y FROM (VALUES (5::float8)) w(y)) ORDER BY g;
