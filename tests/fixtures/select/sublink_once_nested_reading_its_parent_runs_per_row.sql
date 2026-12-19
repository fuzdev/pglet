-- The control: a nested sub-plan reading only its parent's row is correlated to it, and
-- its parent reads the outermost row, so both run per row.
-- @test
SELECT count(DISTINCT r) AS draws FROM (SELECT (SELECT (SELECT random() + h * 0) FROM generate_series(1, 1) h WHERE g > 0) AS r FROM generate_series(1, 4) g) s;
