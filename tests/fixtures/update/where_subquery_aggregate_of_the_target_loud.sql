-- An aggregate in a `WHERE` subquery whose argument names only the target's columns
-- belongs to the `UPDATE`'s level, where 18.7 refuses it; pglet evaluated it per target
-- row and updated every row (`EDGES.md` row 303).
-- @expect-error: aggregate functions are not allowed in WHERE (42803)
-- @setup
CREATE TABLE wa_t (a INT, b INT);
CREATE TABLE wa_g (k INT);
INSERT INTO wa_t VALUES (1, 1), (2, 2);
INSERT INTO wa_g VALUES (1);
-- @test
UPDATE wa_t SET b = 9 WHERE a = (SELECT max(wa_t.a) FROM wa_g);
