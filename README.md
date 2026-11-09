# DataShield

A password manager that lives in your terminal. Every secret stays on your
machine, encrypted with the algorithm you pick. No cloud, no account, no
subscription.

```sh
curl -fsSL https://datashield.aeratic.com/install | sh -s -- tui
```

macOS and Linux today; Windows coming.

## In this repository

| Folder | What |
| --- | --- |
| `DataShield-Core/` | The vault format, cryptography, sync and data model shared by every front-end |
| `DataShield-TUI/` | The terminal interface |
| `DataShield-GUI/` | The graphical interface (coming) |
| `extension/` | Browser extension (Chrome, Firefox) for login assist |
| `dist/` | Packaging: installer, macOS bundle, Linux launcher |
| `docs/` | Storage standard, login assist, security notes |

## Use it from Claude Code, Codex or any MCP agent

`datashield-tui mcp` is a small [MCP](https://modelcontextprotocol.io) server
that forwards tool calls to the DataShield running on your machine. Nothing
new is decrypted: the vault stays open only inside DataShield, and the bridge
talks to it over `127.0.0.1`.

1. In DataShield: settings (`,`) → section RAG / API → **token file (MCP)** on
   (and **serve items** / **serve memo** for what you want searchable).
2. Register the bridge once:

   ```sh
   # macOS (the app bundle)
   claude mcp add datashield -- /Applications/DataShield.app/Contents/Resources/datashield-tui mcp
   # Linux
   claude mcp add datashield -- datashield-tui mcp
   ```

   Codex: `codex mcp add datashield -- datashield-tui mcp`.

Tools: `datashield_search`, `datashield_totp` (off until you switch *API
TOTP* on), `datashield_reveal` (off until you switch *API reveal* on) and
`datashield_status`. Lock or close the vault
and every tool answers *vault-locked*. Details in [docs/MCP.md](docs/MCP.md).

## Build from source

```sh
cargo build --release -p datashield-tui     # → target/release/datashield-tui
dist/macos/build-app.sh                     # macOS: → target/macos.noindex/DataShield.app
```

See `dist/README.md` for the Linux launcher and `docs/STORAGE-STANDARD.md` for
the vault format.

## License

GPL-3.0-or-later. DataShield's macOS bundle ships a copy of the
[kitty](https://github.com/kovidgoyal/kitty) terminal, also GPLv3.
