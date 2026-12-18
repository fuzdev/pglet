-- `UPDATE … FROM`: an aggregate over only the source's columns is the write's too.
-- @expect-error: aggregate functions are not allowed in WHERE (42803)
-- @setup
CREATE TABLE wa_t (a INT, b INT);
CREATE TABLE wa_g (k INT);
INSERT INTO wa_t VALUES (1, 1), (2, 2);
INSERT INTO wa_g VALUES (1);
-- @test
UPDATE wa_t SET b = 9 FROM wa_g WHERE wa_g.k = (SELECT max(wa_g.k) FROM wa_g g2);
