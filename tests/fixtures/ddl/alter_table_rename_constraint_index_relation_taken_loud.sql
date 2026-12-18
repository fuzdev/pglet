-- A `PRIMARY KEY` renamed onto a name the relation namespace holds is `42P07`: its index
-- takes the name first.
-- @profile-lock
-- @expect-message
-- @setup
CREATE TABLE cp (id serial PRIMARY KEY, v text UNIQUE, n int CHECK (n > 0), m int, UNIQUE (m, n));
CREATE INDEX cp_lower ON cp (lower(v)) WHERE n > 1;
CREATE TABLE cc (pid int REFERENCES cp (id), pm int, pn int, FOREIGN KEY (pm, pn) REFERENCES cp (m, n));
INSERT INTO cp (v, n, m) VALUES ('a', 5, 1), ('b', 7, 2);
INSERT INTO cc VALUES (1, 1, 5);
-- @expect-error: relation "cc" already exists
-- @test
ALTER TABLE cp RENAME CONSTRAINT cp_pkey TO cc;
