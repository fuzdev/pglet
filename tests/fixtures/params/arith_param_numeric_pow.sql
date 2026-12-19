-- `numeric ^ unknown` resolves to `numeric ^ numeric` on 18.7, so the parameter is a
-- `numeric` and so is the result, on `Describe` as at execute.
-- @setup
CREATE TABLE apn (n NUMERIC);
INSERT INTO apn VALUES (1.5);
-- @param $1 numeric 2
-- @param $2 numeric 3
-- @test
SELECT n ^ $1 AS q, power(n, $2) AS r FROM apn;
