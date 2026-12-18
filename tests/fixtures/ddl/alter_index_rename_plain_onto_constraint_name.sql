-- A plain index takes a name a `CHECK` holds: only a constraint's index meets the
-- constraint names.
-- @setup
CREATE TABLE cp (id serial PRIMARY KEY, v text UNIQUE, n int CHECK (n > 0), m int, UNIQUE (m, n));
CREATE INDEX cp_lower ON cp (lower(v)) WHERE n > 1;
CREATE TABLE cc (pid int REFERENCES cp (id), pm int, pn int, FOREIGN KEY (pm, pn) REFERENCES cp (m, n));
INSERT INTO cp (v, n, m) VALUES ('a', 5, 1), ('b', 7, 2);
INSERT INTO cc VALUES (1, 1, 5);
-- @test
ALTER INDEX cp_lower RENAME TO cp_n_check;
SELECT indexname FROM pg_indexes WHERE tablename = 'cp' ORDER BY 1;
