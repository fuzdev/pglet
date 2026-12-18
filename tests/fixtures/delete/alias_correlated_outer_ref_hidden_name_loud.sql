-- The correlated half of `alias_hides_the_table_name_in_where`: the outer chain carries
-- the alias, so the table's own name reaches no frame.
-- @setup
CREATE TABLE dhp (id INT, v TEXT);
CREATE TABLE dhc (yv TEXT);
INSERT INTO dhp VALUES (1, 'hit'), (2, 'miss');
INSERT INTO dhc VALUES ('hit');
-- @expect-error: invalid reference to FROM-clause entry for table "dhp" (42P01)
-- @test
DELETE FROM dhp x WHERE EXISTS (SELECT 1 FROM dhc WHERE dhc.yv = dhp.v);
