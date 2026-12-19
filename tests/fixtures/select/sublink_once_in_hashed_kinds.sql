-- A hashed `IN` set compares across the integer widths, and by bytes over `text` and
-- `uuid`.
-- @setup
CREATE TABLE hk (i2 SMALLINT, i8 BIGINT, t TEXT, u UUID);
INSERT INTO hk SELECT g, g * 10, 't' || g, ('00000000-0000-0000-0000-00000000000' || g)::uuid FROM generate_series(1, 6) g;
-- @test
SELECT i2 FROM hk WHERE i2 IN (SELECT i8 / 10 FROM hk WHERE i8 > 30) AND t IN (SELECT 't' || (i8 / 10) FROM hk) AND u IN (SELECT u FROM hk WHERE i2 <> 5) ORDER BY i2;
