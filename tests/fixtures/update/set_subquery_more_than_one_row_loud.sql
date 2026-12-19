-- A `SET` right-hand side reading two rows for a target row is 18.7's cardinality
-- violation, and nothing is written.
-- @expect-error: more than one row returned by a subquery used as an expression (21000)
-- @setup
CREATE TABLE su_t (id INT, a INT);
CREATE TABLE su_g (tid INT, v INT);
INSERT INTO su_t VALUES (1, 0), (2, 0);
INSERT INTO su_g VALUES (1, 10), (2, 20), (2, 21);
-- @test
UPDATE su_t SET a = (SELECT v FROM su_g WHERE su_g.tid = su_t.id);
