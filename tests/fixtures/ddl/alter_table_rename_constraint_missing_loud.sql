-- A name no constraint of the table holds is `42704`, in `get_relation_constraint_oid`'s words.
-- @profile-lock
-- @expect-message
-- @setup
CREATE TABLE cp (id serial PRIMARY KEY, v text UNIQUE, n int CHECK (n > 0), m int, UNIQUE (m, n));
CREATE INDEX cp_lower ON cp (lower(v)) WHERE n > 1;
CREATE TABLE cc (pid int REFERENCES cp (id), pm int, pn int, FOREIGN KEY (pm, pn) REFERENCES cp (m, n));
INSERT INTO cp (v, n, m) VALUES ('a', 5, 1), ('b', 7, 2);
INSERT INTO cc VALUES (1, 1, 5);
-- @expect-error: constraint "cp_nothing" for table "cp" does not exist
-- @test
ALTER TABLE cp RENAME CONSTRAINT cp_nothing TO cp_other;
