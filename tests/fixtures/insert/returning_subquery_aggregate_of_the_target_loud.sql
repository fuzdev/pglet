-- The `INSERT … RETURNING` spelling.
-- @expect-error: aggregate functions are not allowed in RETURNING (42803)
-- @setup
CREATE TABLE wa_t (a INT, b INT);
CREATE TABLE wa_g (k INT);
INSERT INTO wa_t VALUES (1, 1), (2, 2);
INSERT INTO wa_g VALUES (1);
-- @test
INSERT INTO wa_t VALUES (3, 3) RETURNING (SELECT max(wa_t.a) FROM wa_g);
