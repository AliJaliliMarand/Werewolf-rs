# Werewolf for Telegram — Rust Rewrite

A Rust rewrite of the **Werewolf for Telegram** bot, designed to run on **Cloudflare Workers + Durable Objects** with no external database, no TCP server, and no long-running VM.

Maintained by [RedemptionMHA](https://github.com/RedemptionMHA).

## Features

- Full game engine: lobby, night actions, day discussion, voting, win conditions, and role-specific mechanics.
- Telegram bot with inline keyboards for joining and private action/vote menus.
- Cloudflare Worker webhook + one SQLite-backed Durable Object per group chat.
- Persistent per-group settings managed through `/config`:
  - Timers (day, night, lynch, extend)
  - Role enable/disable and validation
  - Game mechanics flags
  - Group mode and max players
  - Group language and language variants
  - GIF / sticker media per game situation
- Localized language files loaded from `data/languages` as Cloudflare static assets, with English as the master fallback.
- Persian Normal/NSFW translations with Persian fallback support.
- Durable outbox with Telegram retry/backoff handling and alarm-based game deadlines.
- Optional GIF or sticker media for start, night-action, and win/no-winner situations.

## Requirements

- Rust stable
- WebAssembly target:
  ```bash
  rustup target add wasm32-unknown-unknown
  ```
- `worker-build` 0.10:
  ```bash
  cargo install worker-build --version 0.10.0
  ```
- Node.js and Wrangler:
  ```bash
  npm install -g wrangler
  wrangler login
  ```
- A Telegram bot created through [@BotFather](https://t.me/BotFather).
- A Cloudflare account (the Workers free plan supports SQLite Durable Objects).

## Deployment Guide

### 1. Create the Telegram bot

1. Open [@BotFather](https://t.me/BotFather) in Telegram.
2. Run `/newbot` and follow the prompts.
3. Save the **bot token**. Never commit it to the repository.
4. For group use, disable privacy mode so group commands reach the bot:
   - Send `/setprivacy` to BotFather.
   - Select the bot.
   - Choose **Disable**.
5. Every player should open a private chat with the bot and press **Start** once, because roles, night actions, and votes are sent privately.

### 2. Configure Cloudflare secrets

From the worker directory:

```bash
cd crates/worker
wrangler secret put TELEGRAM_BOT_TOKEN
wrangler secret put WEBHOOK_SECRET
```

Paste the bot token when prompted for `TELEGRAM_BOT_TOKEN`.

For `WEBHOOK_SECRET`, generate a random value first, for example:

```bash
openssl rand -hex 32
```

Keep this value; it must be supplied again when registering the Telegram webhook. Do not put either secret in `wrangler.toml`, source code, `.dev.vars`, or the repository.

Optional plain environment variables (set in `wrangler.toml` or the Cloudflare dashboard):

| Variable | Default | Purpose |
| --- | --- | --- |
| `MAX_SENDS_PER_RUN` | `20` | Maximum Telegram calls drained per invocation (clamped to 1–40). |
| `TELEGRAM_API_BASE` | `https://api.telegram.org` | Override for a local/mock Bot API in development. |

If the name `werewolf-bot` is already taken on your Cloudflare account, change `name` in `crates/worker/wrangler.toml` before deploying.

### 3. Deploy the Worker

From `crates/worker`:

```bash
wrangler deploy
```

The custom build runs `worker-build --release` and uploads the language XML files from `data/languages` as private static assets bound to the Worker. Wrangler prints the deployed URL, typically:

```text
https://<your-worker-subdomain>.workers.dev
```

Verify the deployment:

```bash
curl https://<your-worker-subdomain>.workers.dev/health
```

A successful health check returns HTTP `200`.

### Automated deployment with GitHub Actions

The workflow at `.github/workflows/deploy.yml` deploys the Worker automatically on pushes to `main` that change Rust, Worker, or language-asset files. It can also be run manually from the GitHub **Actions** tab with **Run workflow**.

Add these repository secrets under **Settings → Secrets and variables → Actions**:

| Secret | Purpose |
| --- | --- |
| `CLOUDFLARE_API_TOKEN` | Cloudflare API token with permission to edit Workers scripts (the **Edit Cloudflare Workers** token template is sufficient). |
| `CLOUDFLARE_ACCOUNT_ID` | Your Cloudflare account ID, shown on the Workers & Pages dashboard or with `wrangler whoami`. |

The existing Worker secrets `TELEGRAM_BOT_TOKEN` and `WEBHOOK_SECRET` stay stored in Cloudflare and are preserved across deployments; they do not need to be added to GitHub. The workflow installs the Rust Wasm target and `worker-build`, then runs `wrangler deploy` from `crates/worker`.

### 4. Register the Telegram webhook

Replace the placeholders below with your bot token, deployed Worker URL, and webhook secret:

```bash
curl -X POST "https://api.telegram.org/bot<BOT_TOKEN>/setWebhook" \
  --data-urlencode "url=https://<your-worker-subdomain>.workers.dev/webhook" \
  --data-urlencode "secret_token=<WEBHOOK_SECRET>" \
  --data-urlencode 'allowed_updates=["message","callback_query"]'
```

Check that Telegram accepted it:

```bash
curl "https://api.telegram.org/bot<BOT_TOKEN>/getWebhookInfo"
```

The Worker rejects webhook requests with a missing or incorrect `X-Telegram-Bot-Api-Secret-Token` header.

### 5. Start playing

1. Add the bot to a Telegram group.
2. Send `/startgame` or `/startchaos`.
3. Players join with the inline **Join** button or `/join`.
4. The game advances through night, day, and voting phases automatically.

## Commands

### Game commands

- `/startgame` — start a normal lobby.
- `/startchaos` — start a chaos lobby.
- `/join` — join the current lobby (or resend the Join button).
- `/flee` — leave the lobby.
- `/players` — show the current game players.
- `/forcestart` — start a lobby early (group admin).
- `/extend [seconds]` — extend the lobby timer (group admin).

### Configuration

`/config` opens a private admin menu for the group. It includes:

- **Timers** — day, night, lynch, and extend settings.
- **Role Config** — enable/disable roles and validate the role set.
- **Mechanics** — game flags such as secret lynch and role reveal behavior.
- **Group Settings** — language/variant, group mode, max players.
- **GIFs & Stickers** — per-situation media configuration.

Language changes apply immediately to a running game; other settings are snapshotted into each new game.

### GIF and sticker media

Group admins can configure media per game situation:

- **GIF with caption:**
  Send a GIF with caption `/setgif <situation>`.
- **Sticker or replying to existing media:**
  Reply to the GIF/sticker with `/setgif <situation>`.
- **Remove configured media:**
  `/cleargif <situation>`
- **List configured media:**
  `/gifs` or `/media`

Stickers cannot carry captions in Telegram, so use the reply method for stickers.

Supported situations:

`start`, `chaos`, `wolves`, `sk`, `burn`, `wolves_spotted`, `sk_spotted`, `burning_bar`, `win_wolves`, `win_village`, `win_tanner`, `win_cult`, `win_sk`, `win_arsonist`, `win_lovers`, `no_winner`

Configured media is stored per group and copied into new games. GIFs are sent with `sendAnimation` and stickers with `sendSticker`, followed by the normal text message so buttons and player mentions remain intact.

## Local Development

Create an ignored `.dev.vars` file in `crates/worker` with test values:

```dotenv
TELEGRAM_BOT_TOKEN=your-test-token
WEBHOOK_SECRET=your-test-secret
```

Run the Worker locally:

```bash
cd crates/worker
wrangler dev
```

Local Telegram delivery requires a public tunnel or an override through `TELEGRAM_API_BASE`. Never commit `.dev.vars`, `.env` files, bot tokens, or webhook secrets.

## Tests and Checks

From the repository root:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p werewolf-worker --target wasm32-unknown-unknown
```

## Project Structure

```text
crates/
  balance/   Role balancing and random selection
  control/   Control server binary
  db/        Database abstractions
  domain/    Core enums, roles, teams, group config
  engine/    Pure game engine and effects
  lang/      XML language loading, formatting, fallbacks
  node/      Game node binary
  proto/     Internal protocol and serialization
  telegram/  Telegram API models, requests, client trait
  worker/    Cloudflare Worker, Durable Object, webhook runtime
data/
  languages/  Localized XML language files
  schema/     Reference SQL schema
```

The core dependency direction is `balance → domain`, `lang` independent, `proto → domain`, `engine → domain, balance, lang, telegram`, and `worker → engine, telegram, domain, lang`.

## Security Notes

- Telegram bot tokens and webhook secrets are stored only as Cloudflare Worker secrets.
- `.dev.vars`, `.env`, build output, Wrangler cache, and local caches are ignored by `.gitignore`.
- Webhook requests are verified against `WEBHOOK_SECRET`.
- Admin-only commands and config callbacks check group admin status.
- Game state and group settings are stored per chat in Durable Object storage.

## License

GPL-3.0-only. See [LICENSE.md](LICENSE.md). This project is a Rust rewrite of the original **Werewolf for Telegram** bot.
