-- Renaming a `PRIMARY KEY`'s or a `UNIQUE`'s index renames the constraint with it.
-- @setup
CREATE TABLE cp (id serial PRIMARY KEY, v text UNIQUE, n int CHECK (n > 0), m int, UNIQUE (m, n));
CREATE INDEX cp_lower ON cp (lower(v)) WHERE n > 1;
CREATE TABLE cc (pid int REFERENCES cp (id), pm int, pn int, FOREIGN KEY (pm, pn) REFERENCES cp (m, n));
INSERT INTO cp (v, n, m) VALUES ('a', 5, 1), ('b', 7, 2);
INSERT INTO cc VALUES (1, 1, 5);
-- @test
ALTER INDEX cp_pkey RENAME TO cp_ident;
ALTER INDEX cp_v_key RENAME TO cp_v_unique;
SELECT c.conname, c.contype::text FROM pg_constraint c JOIN pg_class t ON t.oid = c.conrelid WHERE t.relname = 'cp' AND c.contype IN ('p', 'u') ORDER BY 1;
