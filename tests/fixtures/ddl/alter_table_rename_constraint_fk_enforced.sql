-- A renamed `FOREIGN KEY` still holds, and its violation names the new name.
-- @profile-lock
-- @expect-message
-- @setup
CREATE TABLE cp (id serial PRIMARY KEY, v text UNIQUE, n int CHECK (n > 0), m int, UNIQUE (m, n));
CREATE INDEX cp_lower ON cp (lower(v)) WHERE n > 1;
CREATE TABLE cc (pid int REFERENCES cp (id), pm int, pn int, FOREIGN KEY (pm, pn) REFERENCES cp (m, n));
INSERT INTO cp (v, n, m) VALUES ('a', 5, 1), ('b', 7, 2);
INSERT INTO cc VALUES (1, 1, 5);
-- @expect-error: insert or update on table "cc" violates foreign key constraint "cc_parent"
-- @test
ALTER TABLE cc RENAME CONSTRAINT cc_pid_fkey TO cc_parent;
INSERT INTO cc VALUES (99, NULL, NULL);
