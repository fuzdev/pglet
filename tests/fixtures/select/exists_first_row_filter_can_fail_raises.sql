-- A correlated `EXISTS` whose filter can fail on a row after its first match is
-- evaluated whole: 18.7 picks the hashed alternative over these few rows and divides
-- by every `v`, so `22012` is its answer, and stopping at the first match would answer.
-- @expect-error: division by zero
-- @setup
CREATE TABLE eff_o (id INT);
CREATE TABLE eff_g (k INT, v INT);
INSERT INTO eff_o VALUES (1), (2), (3);
INSERT INTO eff_g VALUES (1, 5), (1, 0), (2, 5), (2, 0);
-- @test
SELECT o.id, EXISTS (SELECT 1 FROM eff_g g WHERE g.k = o.id AND 10 / g.v > 0) FROM eff_o o ORDER BY 1;
