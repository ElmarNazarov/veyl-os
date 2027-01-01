-- New chats take the mode of their agent. Chats from before keep working as
-- they did, inside their project folder.
ALTER TABLE agents ADD COLUMN mode TEXT NOT NULL DEFAULT 'ask';
ALTER TABLE chats ADD COLUMN mode TEXT NOT NULL DEFAULT 'strict';
