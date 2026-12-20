-- A key over a `COLLATE "C"` column, read past a cursor, is in the order of the bytes.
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
SELECT position FROM m WHERE list_id = 1 AND position > 'B' ORDER BY position;
