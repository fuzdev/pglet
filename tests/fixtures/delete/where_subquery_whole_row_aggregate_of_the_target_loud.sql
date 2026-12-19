-- A whole-row aggregate of the target, `count(t.*)`, is the target level's as a column
-- of it is; pglet deleted every row.
-- @expect-error: aggregate functions are not allowed in WHERE (42803)
-- @setup
CREATE TABLE ww_t (a INT);
CREATE TABLE ww_g (k INT);
INSERT INTO ww_t VALUES (1), (2);
INSERT INTO ww_g VALUES (1);
-- @test
DELETE FROM ww_t WHERE (SELECT count(ww_t.*) FROM ww_g) = 2;
