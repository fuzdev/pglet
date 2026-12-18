-- A name no relation holds is `42P01`.
-- @expect-message
-- @expect-error: relation "nosuch" does not exist
-- @test
ALTER INDEX nosuch RENAME TO other;
