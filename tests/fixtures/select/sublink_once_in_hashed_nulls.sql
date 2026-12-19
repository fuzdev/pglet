-- A run-once `IN` set is hashed from its second probe. Its three-valued answer is the
-- scan's: a match is true, no match over a set holding a NULL is NULL, a NULL operand
-- is NULL.
-- @test
SELECT g, g IN (SELECT x FROM (VALUES (1), (NULL), (3)) v(x)) AS is_in, g NOT IN (SELECT x FROM (VALUES (1), (NULL), (3)) v(x)) AS not_in FROM (SELECT g FROM generate_series(1, 4) g UNION ALL SELECT NULL) s ORDER BY g;
