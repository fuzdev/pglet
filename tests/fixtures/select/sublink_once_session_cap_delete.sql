-- The spine's session cap: an uncorrelated `IN` whose sub-plan holds another, each run once
-- per statement, deleting every session past the newest two but the current one.
-- @setup
CREATE TABLE sess (id TEXT PRIMARY KEY, account_id INT NOT NULL, created_at INT NOT NULL);
INSERT INTO sess SELECT 's' || g, g % 2, g FROM generate_series(1, 12) g;
-- @test
WITH d AS (DELETE FROM sess WHERE id IN (SELECT id FROM sess WHERE id IN (SELECT id FROM sess WHERE account_id = 1 AND id <> 's11' ORDER BY created_at DESC, id DESC OFFSET 2) ORDER BY id FOR UPDATE) RETURNING id) SELECT id FROM d ORDER BY id;
