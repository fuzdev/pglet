-- The `RETURNING` half of `alias_hides_the_table_name_in_where`, whose namespace is
-- built separately.
-- @setup
CREATE TABLE dar (a INT, b INT);
INSERT INTO dar VALUES (1, 10);
-- @expect-error: invalid reference to FROM-clause entry for table "dar" (42P01)
-- @test
DELETE FROM dar AS x RETURNING dar.a;
