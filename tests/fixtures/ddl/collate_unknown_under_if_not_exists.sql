-- An `IF NOT EXISTS` that skips never looks its collation up, in `CREATE TABLE` or `ADD COLUMN`.
-- @profile-lock
-- @setup
CREATE TABLE t1 (id int PRIMARY KEY, c text);
INSERT INTO t1 VALUES (1, 'x');
CREATE TABLE IF NOT EXISTS t1 (v text COLLATE "nope");
ALTER TABLE t1 ADD COLUMN IF NOT EXISTS c text COLLATE "nope";
-- @test
SELECT * FROM t1;
