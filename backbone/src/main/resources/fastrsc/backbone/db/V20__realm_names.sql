-- The realms are named radium (Uranium's rules) and kimchi (Coleslaw's), as the deployment's files name them: a realm
-- named authentic or cabbage is renamed in place, keeping its id and so every row that refers to it.
UPDATE realms SET name = 'radium' WHERE name = 'authentic';
UPDATE realms SET name = 'kimchi' WHERE name = 'cabbage';
