-- A target alias, `AS` and bare: the `WHERE` and `RETURNING` resolve it, and `*` and
-- `<alias>.*` expand to the target's columns.
-- @profile-lock
-- @setup
CREATE TABLE dal (a INT PRIMARY KEY, b INT);
INSERT INTO dal VALUES (1, 10), (2, 20), (3, 30);
DELETE FROM dal x WHERE x.b > 25;
-- @test
DELETE FROM dal AS x WHERE x.a = 1 RETURNING x.a, x.*, *;
