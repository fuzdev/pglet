-- An aggregate whose argument names a column of its own subquery belongs there, the
-- target's column beside it included: answered on both.
-- @setup
CREATE TABLE wa_t (a INT, b INT);
CREATE TABLE wa_g (k INT);
INSERT INTO wa_t VALUES (1, 1), (2, 2);
INSERT INTO wa_g VALUES (1);
-- @test
UPDATE wa_t SET b = (SELECT max(wa_t.a + wa_g.k) FROM wa_g) RETURNING a, b;
