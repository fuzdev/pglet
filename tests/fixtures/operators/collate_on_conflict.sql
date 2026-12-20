-- An arbiter key may carry the index's `COLLATE`.
-- @profile-lock
-- @setup
CREATE TABLE w (id int PRIMARY KEY, v text, k varchar(5));
INSERT INTO w VALUES (1, 'b', 'x'), (2, 'B', 'Y'), (3, 'a', 'z'), (4, 'A', NULL), (5, NULL, 'W');
CREATE INDEX w_v ON w (v COLLATE "C" DESC, (lower(k)) COLLATE "C");
CREATE UNIQUE INDEX w_u ON w (v COLLATE "C");
-- @test
INSERT INTO w VALUES (6, 'b', 'n') ON CONFLICT (v COLLATE "C") DO UPDATE SET k = 'up' RETURNING id, k;
