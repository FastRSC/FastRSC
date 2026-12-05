-- Every host held for good is on its kind's list: a ban or mute for good of a host held for a while now lists it
-- (IpSanctions.set, PacketFilter.ipBanHost), so a reload, which holds the list's hosts for good and no other, holds it
-- still. Those made so before are listed here.
INSERT INTO ip_sanction_list (kind, host)
SELECT kind, host FROM ip_sanctions WHERE expires_ms IS NULL
ON CONFLICT DO NOTHING;
