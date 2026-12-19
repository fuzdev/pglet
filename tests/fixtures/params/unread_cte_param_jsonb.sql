-- The `jsonb` spelling of `unread_cte_param_typed_from_its_cast`: the unread query's
-- cast types the parameter `jsonb`, and the value is bound through it.
-- @param $1 jsonb {"k": 1}
-- @test
WITH x AS (SELECT $1::jsonb AS a) SELECT 1 AS v;
