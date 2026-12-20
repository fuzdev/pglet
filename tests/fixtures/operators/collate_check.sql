-- A `CHECK` holding a `COLLATE` reads back with it.
-- @profile-lock
-- @setup
CREATE TABLE ck (v text, CONSTRAINT ck_v CHECK (v COLLATE "C" > 'a' AND v < 'z' COLLATE "POSIX"));
-- @test
SELECT pg_get_constraintdef(oid) AS def FROM pg_constraint WHERE conname = 'ck_v';
