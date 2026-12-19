-- An untyped `$N` beside an arithmetic operator takes the other operand's type, as
-- 18.7 resolves `unknown + integer` to `integer + integer` (`{integer}`).
-- @param $1 int4 5
-- @test
SELECT $1 + 1 AS v, 0 * $1 AS w;
