-- Each `EXISTS` level drops its own list.
-- @profile-lock
-- @setup
CREATE TABLE etl_n (x INT, v INT);
INSERT INTO etl_n VALUES (2, 0), (1, 5);
CREATE TABLE etl_n_o (x INT);
INSERT INTO etl_n_o VALUES (1), (2), (3);
-- @test
SELECT EXISTS (SELECT 10 / (o.x - 1) FROM etl_n_o o WHERE EXISTS (SELECT 10 / i.v FROM etl_n i WHERE i.x = o.x));
