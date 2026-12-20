-- An `EXISTS` whose filter holds a nested `EXISTS` is not proved unobservable and runs
-- over every row; the nested one, a comparison filter, stops at its first match. The
-- answers are a whole evaluation's.
-- @setup
CREATE TABLE efx_a (id INT);
CREATE TABLE efx_b (id INT, a_id INT);
CREATE TABLE efx_c (b_id INT, ok BOOLEAN);
INSERT INTO efx_a VALUES (1), (2), (3);
INSERT INTO efx_b VALUES (10, 1), (11, 1), (20, 2), (30, 3);
INSERT INTO efx_c VALUES (11, false), (11, true), (20, false), (30, true), (30, true);
-- @test
SELECT a.id FROM efx_a a WHERE EXISTS (SELECT 1 FROM efx_b b WHERE b.a_id = a.id AND EXISTS (SELECT 1 FROM efx_c c WHERE c.b_id = b.id AND c.ok)) ORDER BY a.id;
