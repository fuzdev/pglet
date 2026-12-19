-- `numeric ^ unknown` is `numeric ^ numeric` on 18.7, so the result is `numeric` on
-- both protocols. pglet's `Describe` declared `double precision` (`EDGES.md` row 54).
-- @setup
CREATE TABLE uop (n NUMERIC);
INSERT INTO uop VALUES (1.5);
-- @test
SELECT n ^ NULL AS a, NULL ^ n AS b, power(n, NULL) AS c FROM uop;
