-- A row-locking clause over a `WITH` query locks no relation, so 18.7 still simplifies.
-- @profile-lock
-- @setup
CREATE TABLE etl_lwq (x INT, v INT);
INSERT INTO etl_lwq VALUES (2, 0), (1, 5);
-- @test
WITH c AS (SELECT * FROM etl_lwq) SELECT EXISTS (SELECT 10 / v FROM c FOR UPDATE);
