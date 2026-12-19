-- The operator's type is the column's, so a fold beside an integer constant is
-- `numeric` and keeps the product's digits (`17.991` on 18.7, not `18`).
-- @setup
CREATE TABLE apf (price NUMERIC);
INSERT INTO apf VALUES (19.99);
-- @param $1 numeric 0.9
-- @test
SELECT COALESCE(price * $1, 0) AS v FROM apf;
