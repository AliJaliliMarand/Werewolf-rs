# werewolf-worker

Cloudflare Workers + Durable Objects host for the pure Rust Werewolf engine.

- One Worker handles the Telegram webhook (`POST /webhook`, or `POST /`).
- One SQLite-backed Durable Object (`ChatRoom`) is created per Telegram chat
  (`CHAT_ROOM.getByName(chat_id)`). It stores the current game and a durable
  outbox as a single JSON document in Durable Object storage.
- The game engine is synchronous and pure. Every engine transition returns
  effects; the Durable Object persists the new state before making network
  calls, drains Telegram effects in small batches, and uses its single alarm for
  both game deadlines and outbox retries.
- Each event is processed under `blockConcurrencyWhile`, so an outbound Telegram
  call cannot interleave with another update or alarm for the same chat.
- Telegram API calls use `worker::Fetch`. There is no TCP, Tokio, async-std, or
  external database.
- All language XML files from `data/languages` are deployed as Cloudflare
  static assets and referenced through the `ASSETS` binding. English is still
  embedded as the master fallback; other languages (and their base-language
  fallback) are fetched and parsed on demand. A group admin selects the group
  language under `/config` → `Group Settings` → `Change Language`.

## Prerequisites

- Rust with the `wasm32-unknown-unknown` target:
  `rustup target add wasm32-unknown-unknown`.
- `worker-build` 0.10 (or `cargo install worker-build --version 0.10.0`).
- Wrangler, logged in to Cloudflare.
- A Telegram bot created with [@BotFather](https://t.me/BotFather).

## Configure

From this directory (`crates/worker`):

```bash
wrangler secret put TELEGRAM_BOT_TOKEN
wrangler secret put WEBHOOK_SECRET   # optional but recommended
```

`WEBHOOK_SECRET` is checked against Telegram's
`X-Telegram-Bot-Api-Secret-Token` header. Optional plain variables:

| Variable | Default | Purpose |
| --- | --- | --- |
| `MAX_SENDS_PER_RUN` | `20` | Maximum Telegram calls drained per invocation (clamped to 1–40). |
| `TELEGRAM_API_BASE` | `https://api.telegram.org` | Override for a local/mock Bot API in development. |

`wrangler.toml` declares the `CHAT_ROOM` Durable Object binding using
`new_sqlite_classes`, which is available on the Workers free plan. It also
binds `../../data/languages` as static assets under the `ASSETS` binding
(`run_worker_first = true`, so the XML files are only served to the Worker via
that binding, not as public routes). All 212 language files ship with the
deployment without adding to the Worker/WASM script-size limit.

For a group bot, disable BotFather's privacy mode (`/setprivacy` → Disable) so
plain commands such as `/startgame` reach the bot, or address commands as
`/startgame@YourBot`. Every player should also open a private chat with the bot
and press Start once, because roles and night actions are delivered by PM.

## Build and deploy

```bash
wrangler deploy
```

Register the webhook (replace the placeholders; generate a secret with
`openssl rand -hex 32`):

```bash
curl -X POST "https://api.telegram.org/bot<BOT_TOKEN>/setWebhook" \
  --data-urlencode "url=https://<worker-subdomain>.workers.dev/webhook" \
  --data-urlencode "secret_token=<WEBHOOK_SECRET>" \
  --data-urlencode 'allowed_updates=["message","callback_query"]'
```

Local development can use `wrangler dev` and a `.dev.vars` file with the two
secrets; Telegram needs a public tunnel URL to reach it. A simple health check
is `GET /` or `GET /health`.

## Using the bot

1. Add the bot to a group and send `/startgame` (or `/startchaos`).
2. Players join with the inline Join button or `/join`.
3. A group admin can run `/config` to edit persistent group settings (group
   language and variants, game mode, max players, timers, role enable/disable
   validation, and flags) in a private menu. Language changes also apply to an
   in-progress game (as in the C# bot); the other settings are snapshotted for
   each new game.
4. A group admin can start early with `/forcestart` and adjust the lobby timer
   with `/extend [seconds]`. Other commands include `/players` and `/flee`.
5. A group admin can configure GIF/sticker media under `/config` → `GIFs & Stickers`,
   or with `/setgif <situation>` (caption or reply to media), `/cleargif <situation>`,
   and `/gifs`. Both Telegram animations (GIFs) and stickers are supported.
6. The game advances automatically through night, day, and lynching phases using
   Durable Object alarms; night actions and votes appear as private button
   menus. Callback data embeds the owning group id so private menu clicks are
   routed back to the group's Durable Object and edit/answer the private menu.

## Behaviour notes

- Updates are deduplicated per chat by exact `update_id` membership in a bounded
  window of the 512 highest accepted update IDs. This accepts a previously unseen
  late update even when a higher ID was already handled, while rejecting
  duplicates still inside the window. IDs at or below the retired floor are
  rejected. Updates accepted out of order are still applied in the order they
  reach that chat's Durable Object; this change prevents silent loss but does
  not provide chronological reordering of game actions.
- `getChatMember` is called only for admin-gated group `/config`, `/setgif`,
  `/cleargif`, `/gifs`, `/media`, `/forcestart`, and `/extend` commands and for
  `/config` callback actions, so admin-only behaviour is enforced even after a
  menu has been opened.
- Group settings are stored alongside the game in the Durable Object document
  and copied into each new game's configuration snapshot.
- Messages are sent with Telegram `parse_mode = HTML`, matching the localized
  engine output.
- If a burst of effects exceeds `MAX_SENDS_PER_RUN`, the remainder stays in the
  persistent outbox and a follow-up alarm drains it one second later.
- Telegram 429 and 5xx/transport errors retry with `retry_after` or exponential
  backoff; permanent API errors (for example a blocked bot) drop only that
  outbox entry.
- Outbox delivery is at-least-once: state is persisted before network calls,
  and a crash after a Telegram send but before the next save may resend that
  message on retry.

### Update ordering and deduplication

Telegram webhook requests may be handled concurrently. The room therefore no
longer treats the largest update ID seen as proof that every lower ID has
already been processed. It remembers the most recent 512 accepted IDs and
accepts unseen IDs within that retained range, including late arrivals. Exact
retries are rejected. Once an ID falls below the retired floor, it is treated
as too old and rejected so the deduplication state remains bounded.

This is deliberately a bounded, per-chat mitigation. The Durable Object still
applies accepted events in arrival order, not sorted by `update_id`; a delayed
event can therefore be applied after a newer event. Strict chronological
reordering would require a durable reorder buffer/dispatcher and a defined
wait policy for missing updates. During upgrade, the previous `last_update_id`
is migrated as a conservative floor because the old stored state does not
contain the individual IDs needed to safely distinguish historical duplicates
from late first-time deliveries.
