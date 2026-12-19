-- An aggregate two levels down in a `DELETE`'s `WHERE` whose argument names only the
-- target's columns belongs to the `DELETE`'s level, where 18.7 refuses it; pglet evaluated
-- it per target row and deleted every row (`EDGES.md` row 303).
-- @expect-error: aggregate functions are not allowed in WHERE (42803)
-- @setup
CREATE TABLE wn_t (a INT);
CREATE TABLE wn_g (k INT);
CREATE TABLE wn_h (k INT);
INSERT INTO wn_t VALUES (1), (2);
INSERT INTO wn_g VALUES (1);
INSERT INTO wn_h VALUES (1);
-- @test
DELETE FROM wn_t WHERE EXISTS (SELECT 1 FROM wn_g WHERE (SELECT max(wn_t.a) FROM wn_h) > 0);
