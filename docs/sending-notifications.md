# Sending a notification to everyone with the app

The app reads [`notices.json`](../notices.json) from `main` every time it opens, and shows the newest
notice it has not shown before — as a notification, and as a line on the home screen.

**You can send one from your phone, in about a minute.** No app to install, no console, no key.

## How to send one

1. Open `notices.json` on GitHub **in the browser** (not the GitHub app — its editor is awkward for
   this), and tap the pencil (✏️) to edit.
2. Add an entry **at the top** of the `notices` list. The newest is shown first:

   ```json
   {
     "id": "2026-12-01-new-filters",
     "title": "New filters are in",
     "body": "Open a project, tap Filters, and try the two at the end.",
     "url": ""
   }
   ```

3. Tap **Commit changes** (green button). Choose *Commit directly to the `main` branch*.
4. Done. Everyone who opens the app gets it the next time they open it.

## The three rules

- **`id` must be new every time.** It is how the app knows someone has already seen it. Reuse an id
  and nobody sees the new text. Something like `2026-12-01-something` is enough.
- **A notice is shown once, per phone.** Publishing five at once shows them one per open, newest
  first — not all five together.
- **`url` is optional.** Leave it `""` for a message that is only words; put a link in it and tapping
  the notice opens it.

## Limits the app enforces

- Title cut at 80 characters, body at 280. That is what a notification can show; anything longer is
  cut with `…` rather than spilling.
- An entry with **no `id`** is ignored — it can never be remembered, so it would appear forever.
- An entry with **no title and no body** is ignored.
- A **broken file** (a stray comma, a missing bracket) means the app shows nothing and carries on.
  Nothing breaks, but nothing is sent either — so check the file looks right after editing.

## To check your file before committing

Paste it into any JSON validator (e.g. `jsonlint.com`), or just look at the brackets: every entry is
`{ … }` with a comma *between* entries and none after the last one.

## What this cannot do

It is not a push. The phone learns of a notice the **next time the app opens**, not the moment you
publish. That is the trade for having no server, no Google account and no key to look after.

If a message ever needs to arrive in seconds — "release today, everyone update now" — that needs
Firebase Cloud Messaging, and that decision is written up in `SESSION.MD` §5c.
