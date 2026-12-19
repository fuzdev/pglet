-- `timestamptz - unknown` resolves to `timestamptz - timestamptz` and `date - unknown`
-- to `date - date` on 18.7, so each parameter takes its sibling's type and the
-- difference is an `interval` and a count of days.
-- @setup
CREATE TABLE apd (ts TIMESTAMPTZ, d DATE);
INSERT INTO apd VALUES ('2026-01-02 03:04:05+00', '2026-01-02');
-- @param $1 timestamptz 2026-01-01T00:00:00Z
-- @param $2 date 2025-12-25
-- @test
SELECT ts - $1 AS minus, d - $2 AS days FROM apd;
