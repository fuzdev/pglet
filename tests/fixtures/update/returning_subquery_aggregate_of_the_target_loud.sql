-- The `RETURNING` spelling of `where_subquery_aggregate_of_the_target_loud`.
-- @expect-error: aggregate functions are not allowed in RETURNING (42803)
-- @setup
CREATE TABLE wa_t (a INT, b INT);
CREATE TABLE wa_g (k INT);
INSERT INTO wa_t VALUES (1, 1), (2, 2);
INSERT INTO wa_g VALUES (1);
-- @test
UPDATE wa_t SET b = 9 RETURNING (SELECT max(wa_t.a) FROM wa_g);
