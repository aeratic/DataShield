# MCP — DataShield for local agents

`datashield-tui mcp` speaks the Model Context Protocol on stdin/stdout, the
way Claude Code, Codex, Cursor and the other local agents start a tool
server. It is a bridge and nothing more: every tool call becomes one request
to the agent API of the DataShield running on this machine (`127.0.0.1`, see
`DataShield-TUI/src/api.rs`), and the answer comes back as text.

What that buys you: an agent can say "find the login for the notary" or "give
me the 2FA code for GitHub" and get an answer out of your vault, without you
pasting a password into a prompt, and without the agent ever holding the
vault, the key or the file.

## Setup, once

1. Open DataShield and unlock a vault.
2. Settings (`,` or `:settings`) → section `RAG / API`:
   - **items RAG** and/or **memo RAG** → on, then **serve items** / **serve
     memo** → on, for what you want searchable.
   - **token file (MCP)** → on. This is the switch that makes the bridge work
     without copy-paste (see *Where the token lives*).
   - **API TOTP** → on if you want the agent to get one-time codes. It
     serves the 6-digit code of the moment and never the seed — but that code
     is your second factor for 30 seconds, so it has its own switch.
   - **API reveal** stays off unless you want the agent to read secret
     values (passwords, TOTP seeds).
3. Register the bridge with your agent. Once per machine:

   ```sh
   # macOS, installed as an app
   claude mcp add datashield -- /Applications/DataShield.app/Contents/Resources/datashield-tui mcp
   codex mcp add  datashield -- /Applications/DataShield.app/Contents/Resources/datashield-tui mcp

   # Linux (curl installer / Homebrew / AUR put datashield-tui on PATH)
   claude mcp add datashield -- datashield-tui mcp
   codex mcp add  datashield -- datashield-tui mcp
   ```

   Any other MCP client: command `datashield-tui`, argument `mcp`, transport
   stdio.

From then on: DataShield open with a vault unlocked → the tools work.
Vault locked, closed or DataShield quit → every tool answers `vault-locked`
and the agent asks you to open it.

## Tools

| tool | does | needs |
|---|---|---|
| `datashield_status` | is DataShield up, is this agent authorized | token file |
| `datashield_search` | search items (`scope: items`) or the Memorandum (`scope: memo`); `mode: literal\|rag`, `k` ≤ 50 | serve items / serve memo |
| `datashield_totp` | the current one-time code of an item + seconds left; the seed never leaves | API TOTP |
| `datashield_reveal` | the fields of one item, **secret values included**; `field` narrows to one | API reveal |

`datashield_search` never returns a secret value: only labels, categories,
field names and non-secret text are indexed (see `rag::indexable_fields`).

A tool that is switched off in the settings answers `not-found`, the same as
an unknown id — the API does not report the state of your settings to a
caller, and the bridge adds a hint about which switch may be off.

## Where the token lives

The agent API accepts one admin token per DataShield session, minted at
start and gone when the server stops. Pasting it into an agent's config
every morning is what nobody would do, so with **token file (MCP)** on
DataShield writes it, together with the port, to

- macOS: `~/Library/Application Support/DataShield/agent.json`
- Linux: `~/.local/share/DataShield/agent.json`

owner-only (`0600`), created while the server is up and deleted when it
stops (lock, close, quit, or the setting switched off). The bridge re-reads
it on every call, so there is no cached copy to go stale.

**What this means.** Any process running as your user can read that file
and talk to the API with your rights — the same model as the browser
extension's pairing token and as every password manager CLI. The setting is
off by default and its row says so. If that is not a trade you want, leave
it off and pass the token by hand with `:ragtoken` (clipboard, 20 s).

## Troubleshooting

- `vault-locked` with DataShield open → the **token file (MCP)** row is off,
  or the vault is locked. `datashield_status` tells you which port it tried.
- `bad-scope` → **serve items** (or **serve memo**) is off.
- `model-not-ready` → semantic search was asked for (`mode: rag`) while the
  model is still downloading; retry without `mode`.
- The agent lists the tools but every call fails → run
  `datashield-tui mcp` by hand and type
  `{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"datashield_status"}}`
  — the answer says what the bridge sees.
