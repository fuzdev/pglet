-- A parameter an unread `WITH` query only tests for `NULL` has no type: `42P18`, as on
-- 18.7, where the unread query was not analysed before.
-- @expect-error: could not determine data type of parameter $1
-- @no-profile-lock: the refusal is the parameter inference's, at Parse — no plan runs
-- @param $1 text q
-- @test
WITH x AS (SELECT 1 WHERE $1 IS NULL) SELECT 1 AS v;
