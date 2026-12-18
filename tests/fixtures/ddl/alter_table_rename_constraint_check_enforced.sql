-- A renamed `CHECK` still holds, and its violation names the new name.
-- @expect-message
-- @setup
CREATE TABLE ck (n int CONSTRAINT ck_n_check CHECK (n > 0));
-- @expect-error: new row for relation "ck" violates check constraint "ck_positive"
-- @test
ALTER TABLE ck RENAME CONSTRAINT ck_n_check TO ck_positive;
INSERT INTO ck VALUES (-1);
