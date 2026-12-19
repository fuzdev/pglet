-- A scalar subquery answering two rows is 18.7's cardinality violation.
-- @expect-error: more than one row returned by a subquery used as an expression (21000)
-- @setup
CREATE TABLE sm_g (v INT);
INSERT INTO sm_g VALUES (1), (2);
-- @test
SELECT (SELECT v FROM sm_g) AS v;
