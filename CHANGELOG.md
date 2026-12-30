# Changes

## 1.0.3

- Links to OpenAI and ChatGPT open in your browser: "Open tunnels", "Create a key" and "Open ChatGPT" did nothing before

## 1.0.2

- A tunnel that belongs to both an organisation and a workspace connects again. Tunnels brought in from `tunnel-client` often do, and stayed at "Reconnecting" once they had to start
- "Copy", "Copy a report" and "Copy tunnel ID" copy

## 1.0.1

Nothing changes in how the app works. This release checks that installed copies update themselves.

## 1.0.0

The first release.

- Connects the MCP servers on your Mac to ChatGPT through OpenAI's secure tunnels: commands and HTTP servers, as many as you like
- Shows from the menu bar what is connected, and says what to do when something isn't
- Reconnects after sleep, a lost network or a crash
- Finds tunnels you already set up with `tunnel-client`
- Keeps runtime keys and hidden variables in Keychain
- Opens at login and updates itself
