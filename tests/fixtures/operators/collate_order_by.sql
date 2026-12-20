-- `ORDER BY v COLLATE "C"` is in the order of the bytes, and the column keeps its name.
-- @profile-lock
-- @setup
CREATE TABLE w (id int PRIMARY KEY, v text, k varchar(5));
INSERT INTO w VALUES (1, 'b', 'x'), (2, 'B', 'Y'), (3, 'a', 'z'), (4, 'A', NULL), (5, NULL, 'W');
CREATE INDEX w_v ON w (v COLLATE "C" DESC, (lower(k)) COLLATE "C");
CREATE UNIQUE INDEX w_u ON w (v COLLATE "C");
-- @test
SELECT v COLLATE "C", id FROM w ORDER BY v COLLATE "C" DESC NULLS LAST;
