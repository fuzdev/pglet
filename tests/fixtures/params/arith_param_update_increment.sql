-- The upsert increment idiom: `SET n = n + $1` types the parameter from the column
-- (`{bigint}` on 18.7), and the row holds the sum.
-- @setup
CREATE TABLE apu (id INT PRIMARY KEY, n BIGINT);
INSERT INTO apu VALUES (1, 10);
-- @param $1 int8 5
-- @test
UPDATE apu SET n = n + $1 RETURNING n;
