-- The JVM's WebSocket endpoint that serves the world's fastrsc links: its name (fastrsc_websocket_name), whose links are
-- at /ws/<name>, which the website's world list gives each world for its clients to group worlds by; null for a world
-- served by none. Each boot clears it, and the world sets it once its JVM's endpoint listens.
ALTER TABLE worlds ADD COLUMN link text;
