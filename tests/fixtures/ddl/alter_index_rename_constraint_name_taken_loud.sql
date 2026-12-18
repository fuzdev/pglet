-- A `UNIQUE`'s index renamed onto a `CHECK`'s name on its table is `42710`: the name is free
-- among relations but taken among the table's constraints.
-- @profile-lock
-- @expect-message
-- @setup
CREATE TABLE cp (id serial PRIMARY KEY, v text UNIQUE, n int CHECK (n > 0), m int, UNIQUE (m, n));
CREATE INDEX cp_lower ON cp (lower(v)) WHERE n > 1;
CREATE TABLE cc (pid int REFERENCES cp (id), pm int, pn int, FOREIGN KEY (pm, pn) REFERENCES cp (m, n));
INSERT INTO cp (v, n, m) VALUES ('a', 5, 1), ('b', 7, 2);
INSERT INTO cc VALUES (1, 1, 5);
-- @expect-error: constraint "cp_n_check" for relation "cp" already exists
-- @test
ALTER INDEX cp_v_key RENAME TO cp_n_check;
