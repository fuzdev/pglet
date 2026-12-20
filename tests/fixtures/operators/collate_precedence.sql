-- `COLLATE` beside `||`, before a cast, and over a `NULL`.
-- @profile-lock
-- @setup
CREATE TABLE w (id int PRIMARY KEY, v text, k varchar(5));
INSERT INTO w VALUES (1, 'b', 'x'), (2, 'B', 'Y'), (3, 'a', 'z'), (4, 'A', NULL), (5, NULL, 'W');
CREATE INDEX w_v ON w (v COLLATE "C" DESC, (lower(k)) COLLATE "C");
CREATE UNIQUE INDEX w_u ON w (v COLLATE "C");
-- @test
SELECT 'a' || 'b' COLLATE "C" AS joined, 'a'::text COLLATE "C"::varchar AS cast_after, NULL COLLATE "C" IS NULL AS n FROM w WHERE id = 1;
