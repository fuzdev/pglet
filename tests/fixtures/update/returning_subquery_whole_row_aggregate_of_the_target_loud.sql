-- The `RETURNING` spelling of
-- `delete/where_subquery_whole_row_aggregate_of_the_target_loud`.
-- @expect-error: aggregate functions are not allowed in RETURNING (42803)
-- @setup
CREATE TABLE wr_t (a INT);
CREATE TABLE wr_g (k INT);
INSERT INTO wr_t VALUES (1), (2);
INSERT INTO wr_g VALUES (1);
-- @test
UPDATE wr_t SET a = a + 1 RETURNING (SELECT count(wr_t.*) FROM wr_g);
