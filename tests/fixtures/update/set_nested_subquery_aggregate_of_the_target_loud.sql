-- An aggregate two levels down in an `UPDATE`'s `SET` whose argument names only the
-- target's columns belongs to the `UPDATE`'s level, where 18.7 refuses it; pglet evaluated
-- it per target row and wrote each row's own value (`EDGES.md` row 303).
-- @expect-error: aggregate functions are not allowed in UPDATE (42803)
-- @setup
CREATE TABLE sn_t (a INT, b INT);
CREATE TABLE sn_g (k INT);
CREATE TABLE sn_h (k INT);
INSERT INTO sn_t VALUES (1, 0), (2, 0);
INSERT INTO sn_g VALUES (1);
INSERT INTO sn_h VALUES (1);
-- @test
UPDATE sn_t SET b = (SELECT (SELECT max(sn_t.a) FROM sn_h) FROM sn_g LIMIT 1);
