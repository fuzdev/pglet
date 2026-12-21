-- An `EXISTS` over a bare table, no filter: nothing is evaluated over its rows, so it
-- reads to its first row. A table with rows, one emptied by a delete, and one never
-- written each answer as reading every row does.
-- @setup
CREATE TABLE efbs_full (v INT);
CREATE TABLE efbs_emptied (v INT);
CREATE TABLE efbs_empty (v INT);
INSERT INTO efbs_full SELECT i FROM generate_series(1, 2000) AS s(i);
INSERT INTO efbs_emptied VALUES (1), (2);
DELETE FROM efbs_emptied;
-- @test
SELECT EXISTS (SELECT 1 FROM efbs_full) AS full_rows,
       EXISTS (SELECT * FROM efbs_emptied) AS emptied,
       NOT EXISTS (SELECT v FROM efbs_empty) AS empty;
