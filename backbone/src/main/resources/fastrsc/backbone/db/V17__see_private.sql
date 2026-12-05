-- Addresses and private messages behind one staff capability, see_private, in place of see_ip and read_pms: a deployment
-- that moved either keeps the stricter of the two, the more senior least group (both Admin, 1, by default); the staff
-- chain's groups (0, 1, 2, 3, 8) run senior to junior in number order.
INSERT INTO staff_rules (capability, min_group)
SELECT 'see_private', least(coalesce((SELECT min_group FROM staff_rules WHERE capability = 'see_ip'), 1),
                            coalesce((SELECT min_group FROM staff_rules WHERE capability = 'read_pms'), 1))
WHERE EXISTS (SELECT 1 FROM staff_rules WHERE capability IN ('see_ip', 'read_pms'));
DELETE FROM staff_rules WHERE capability IN ('see_ip', 'read_pms');
