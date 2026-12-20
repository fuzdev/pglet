-- `COLLATE` binds tighter than `||`: the constraint reads back with it on the right operand.
-- @profile-lock
-- @setup
CREATE TABLE ck (v text, w text, CONSTRAINT ck_v CHECK (v || w COLLATE "C" <> 'x'));
-- @test
SELECT pg_get_constraintdef(oid) AS def FROM pg_constraint WHERE conname = 'ck_v';
