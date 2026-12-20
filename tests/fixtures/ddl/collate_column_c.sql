-- A column's `COLLATE` — `"C"`, `"POSIX"`, `ucs_basic`, qualified, after a `DEFAULT`, among the
-- constraints, in `ADD COLUMN` — reads back from `information_schema`; `"default"` reads back NULL.
-- @profile-lock
-- @setup
CREATE TABLE m (
  list_id int NOT NULL,
  position text COLLATE "C" NOT NULL DEFAULT 'a0',
  p varchar(8) NOT NULL COLLATE "POSIX",
  q text[] COLLATE pg_catalog."C",
  r text COLLATE ucs_basic CHECK (r COLLATE "C" <> ''),
  s text COLLATE "default",
  d text DEFAULT 'x' COLLATE "C",
  PRIMARY KEY (list_id, position)
);
ALTER TABLE m ADD COLUMN z text COLLATE "C";
INSERT INTO m (list_id, position, p) VALUES (1, 'a0', 'a'), (1, 'Zz', 'B'), (1, 'B', 'c'), (1, 'a', 'D');
-- @test
SELECT column_name::text AS col, collation_schema::text AS sch, collation_name::text AS coll, column_default::text AS def
FROM information_schema.columns WHERE table_name = 'm' ORDER BY ordinal_position;
