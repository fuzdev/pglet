-- `ALTER INDEX` over a table takes only `RENAME TO`: any other operation is 18.7's
-- `42809 "…" is not an index`, raised before pglet's own refusal of the operation.
-- @expect-error: "ai_t" is not an index (42809)
-- @setup
CREATE TABLE ai_t (a INT);
-- @test
ALTER INDEX ai_t SET (fillfactor = 50);
