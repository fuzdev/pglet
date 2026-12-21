-- 18.7 drops an `EXISTS` sub-select's target list, so a list that fails on some row is
-- never evaluated, whichever row a plan reads first: the range probe on `x` reads
-- `(1, 5)` first, the stripped build's scan `(2, 0)`, and both answer `t`.
-- @profile-lock
-- @setup
CREATE TABLE eft_r (x INT, v INT);
INSERT INTO eft_r VALUES (2, 0), (1, 5);
CREATE INDEX eft_r_x ON eft_r (x);
-- @test
SELECT EXISTS (SELECT 10 / v FROM eft_r WHERE x > 0);
