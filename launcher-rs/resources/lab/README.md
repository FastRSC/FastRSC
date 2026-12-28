# Your FastRSC bot scripts

Each `.ts` file here is a bot script, written in TypeScript against the bot API. The launcher's **Bots** entry runs
them on your own machine: pick a character and a script, then press **Run**.

## Editing

- Open this folder in any editor. VS Code checks and completes the scripts as it is: the bot API's types are in
  `.fastrsc/types/`, and `tsconfig.json` points at them. No `npm install` is needed.
- A script exports `scriptConfig` and `onTick()`. `woodcutter.ts` and `miner.ts` are two to start from; the launcher
  and the lab also offer the examples, read-only, as `examples/<name>`.
- A script imports the library as `@fastrsc/library` and its own files by their paths (`./lib/walk`).
- A bot compiles its script when it is run: Stop it and Run it again to take your changes. A script that does not
  compile is not run, and the launcher says why.

## Running

- The launcher: **Bots**, a script, **Run**. **Edit scripts** opens the lab on this folder.
- With npm: `npm install`, then `npm start` runs the lab on this folder.

## Sync with your account

While you are signed in, the scripts here are kept in step with your scripts on the website, so the same script can
run hosted.

- A file saved here goes to your account within a second or two; one changed on the website comes down here.
- A file deleted on one side, and not changed on the other, is deleted on the other.
- A file changed on both sides keeps your text here, and the account's comes down beside it as `name (account).ts`.
  That file stops syncing until you delete the `(account)` copy; merge what you want first.
- Only `.ts` files sync, and not those in `node_modules` or in folders whose names start with a dot. Your account holds
  at most 256 files and 2 MiB; a file past that stays here only.

## The engine's files

`.fastrsc/` is the bot engine's: the API's types (written again at each engine update), your bots' settings and memory,
and the sync's record. Leave it out of version control; `.gitignore` already does.
