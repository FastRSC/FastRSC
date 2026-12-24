-- The status a hosted bot's script last set (bot.setStatus), as the bot stopped: its lines' fixed parts and values, which
-- the owner's pages put together (docs/hosted-engine.md §13). Cleared as it runs again.
ALTER TABLE hosted_bots ADD COLUMN last_status text;
