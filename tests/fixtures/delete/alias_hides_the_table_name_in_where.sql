-- An alias hides the target's own name (Postgres's `eref`), as `UPDATE`'s does
-- (`update/alias_hides_the_table_name_in_where.sql`).
-- @setup
CREATE TABLE dah (a INT, b INT);
INSERT INTO dah VALUES (1, 10);
-- @expect-error: invalid reference to FROM-clause entry for table "dah" (42P01)
-- @test
DELETE FROM dah AS x WHERE dah.a = 1;
