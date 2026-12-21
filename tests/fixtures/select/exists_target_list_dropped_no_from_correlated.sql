-- A no-`FROM` sub-select reading the enclosing row drops its list per row.
-- @profile-lock
-- @setup
CREATE TABLE etl_nfc (x INT, v INT);
INSERT INTO etl_nfc VALUES (2, 0), (1, 5);
CREATE TABLE etl_nfc_o (x INT);
INSERT INTO etl_nfc_o VALUES (1), (2), (3);
-- @test
SELECT x FROM etl_nfc_o o WHERE EXISTS (SELECT 10 / (o.x - 1)) ORDER BY 1;
