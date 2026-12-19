-- A whole-row aggregate of the subquery's own relation is its own level's, so the write
-- runs: the control to `delete/where_subquery_whole_row_aggregate_of_the_target_loud`.
-- @setup
CREATE TABLE wo_t (a INT, b INT);
CREATE TABLE wo_g (k INT);
INSERT INTO wo_t VALUES (1, 0), (2, 0);
INSERT INTO wo_g VALUES (1), (2), (3);
-- @test
UPDATE wo_t SET b = (SELECT count(wo_g.*) FROM wo_g) RETURNING a, b;
