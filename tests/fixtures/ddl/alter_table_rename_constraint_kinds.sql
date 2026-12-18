-- Each kind a table holds by name takes a new one: a `CHECK`, a `FOREIGN KEY`, and a
-- `PRIMARY KEY` and a `UNIQUE`, whose indexes take the name with them.
-- @setup
CREATE TABLE cp (id serial PRIMARY KEY, v text UNIQUE, n int CHECK (n > 0), m int, UNIQUE (m, n));
CREATE INDEX cp_lower ON cp (lower(v)) WHERE n > 1;
CREATE TABLE cc (pid int REFERENCES cp (id), pm int, pn int, FOREIGN KEY (pm, pn) REFERENCES cp (m, n));
INSERT INTO cp (v, n, m) VALUES ('a', 5, 1), ('b', 7, 2);
INSERT INTO cc VALUES (1, 1, 5);
-- @test
ALTER TABLE cp RENAME CONSTRAINT cp_n_check TO cp_positive;
ALTER TABLE cc RENAME CONSTRAINT cc_pid_fkey TO cc_parent;
ALTER TABLE cp RENAME CONSTRAINT cp_pkey TO cp_key;
ALTER TABLE cp RENAME CONSTRAINT cp_m_n_key TO cp_pair;
SELECT c.conname, c.contype::text, t.relname, coalesce(i.relname, '') AS index_name FROM pg_constraint c JOIN pg_class t ON t.oid = c.conrelid LEFT JOIN pg_class i ON i.oid = c.conindid WHERE t.relname IN ('cp', 'cc') AND c.contype <> 'n' ORDER BY 1;
