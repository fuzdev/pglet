-- A collated literal as a `CASE` / `COALESCE` branch beside a computed `text` sibling.
-- @profile-lock
-- @setup
CREATE TABLE cc (id int PRIMARY KEY, n int, v text);
INSERT INTO cc VALUES (1, 9, 'a'), (2, 10, 'B');
-- @test
SELECT CASE WHEN id = 1 THEN 'z' COLLATE "C" ELSE v || 'q' END AS c,
  coalesce(NULL COLLATE "C", v || 'r') AS d FROM cc ORDER BY c;
