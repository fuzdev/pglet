-- An aggregate two levels down in a `DELETE`'s `WHERE` over its own level's columns stays
-- there: the nested check refuses only an aggregate no level below the `DELETE` may own.
-- @setup
CREATE TABLE wo_t (a INT);
CREATE TABLE wo_g (k INT);
CREATE TABLE wo_h (k INT);
INSERT INTO wo_t VALUES (1), (2);
INSERT INTO wo_g VALUES (1);
INSERT INTO wo_h VALUES (5);
-- @test
DELETE FROM wo_t WHERE EXISTS (SELECT 1 FROM wo_g WHERE (SELECT max(wo_h.k) FROM wo_h) > wo_t.a) RETURNING a;
