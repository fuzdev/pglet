-- An untyped `NULL` beside a `real` is resolved by the operator, `real op real`, so the
-- result is `real` on both protocols, as on 18.7. pglet's simple-query walk promoted it
-- to `double precision` (`EDGES.md` row 54).
-- @setup
CREATE TABLE uor (f4 REAL);
INSERT INTO uor VALUES (1.5);
-- @test
SELECT f4 + NULL AS a, NULL - f4 AS b, f4 * NULL AS c, NULL / f4 AS d FROM uor;
