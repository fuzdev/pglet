-- `ALTER INDEX … RENAME TO` over a table renames the table, as 18.7 allows for `RENAME`.
-- @setup
CREATE TABLE ti (a int);
INSERT INTO ti VALUES (1);
-- @test
ALTER INDEX ti RENAME TO tj;
SELECT count(*) FROM tj;
