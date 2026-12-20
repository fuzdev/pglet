-- An `EXISTS` target list that can fail is evaluated over every row, on both builds:
-- which row is first is the plan's — the range probe on `x` reads `(1, 5)` first, the
-- stripped build's scan `(2, 0)` — so evaluating the first row alone would answer on one
-- build and refuse on the other. 18.7 drops the list and answers `t`; `22012` here is
-- `EDGES.md` row 320's over-refusal, the same on both builds.
-- @expect-error: division by zero
-- @profile-lock
-- @setup
CREATE TABLE eft_r (x INT, v INT);
INSERT INTO eft_r VALUES (2, 0), (1, 5);
CREATE INDEX eft_r_x ON eft_r (x);
-- @test
SELECT EXISTS (SELECT 10 / v FROM eft_r WHERE x > 0);
