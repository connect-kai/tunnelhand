<p align="center">
  <img src="docs/icon.png" width="112" alt="">
</p>

<h1 align="center">Tunnelhand</h1>

<p align="center">Keeps the MCP servers on your Mac connected to ChatGPT, from the menu bar.</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/hero-dark.png">
    <img src="docs/hero-light.png" width="860" alt="Tunnelhand’s settings window and its panel in the menu bar">
  </picture>
</p>

OpenAI's [secure MCP tunnels](https://github.com/openai/tunnel-client) let ChatGPT use an MCP server that runs on your own Mac, without opening a port. Tunnelhand runs OpenAI's `tunnel-client` for you, so there are no commands to remember, no keys in shell files and nothing to restart after your Mac sleeps.

- **Any MCP server.** A command with its arguments and variables, or an HTTP address.
- **Several tunnels at once,** each switched on and off by itself.
- **Honest status.** Connected means OpenAI's service and your server both answer. When one doesn't, the panel says which and offers the fix.
- **Comes back by itself** after sleep, a lost network, a crashed server or a restart.
- **Finds what you have.** Tunnels set up with `tunnel-client` by hand can be brought in, without starting them twice.
- **Keys stay in Keychain.** Runtime keys and hidden variables are never written to a file.

## Install

Needs macOS 14 or later, on Apple silicon or Intel.

```sh
brew install --cask connect-kai/tap/tunnelhand
```

Or download `Tunnelhand-<version>.zip` from the [latest release](https://github.com/connect-kai/tunnelhand/releases/latest) and move the app to Applications.

### The first time you open it

Tunnelhand isn't notarized by Apple yet, so macOS says it can't check the app:

1. Open Tunnelhand and press **Done** in the warning.
2. Go to **System Settings › Privacy & Security**, scroll down, and choose **Open Anyway** next to Tunnelhand.

After an update macOS may ask whether Tunnelhand can use its Keychain item. Choose **Always Allow**. It asks because each version has a signature of its own until the app is signed with an Apple certificate.

## Set up a tunnel

Tunnelhand opens a short setup the first time. You need two things from OpenAI, and the app links to both pages:

1. A **tunnel ID**, from [Tunnels](https://platform.openai.com/settings/organization/tunnels).
2. A **runtime key** that may use tunnels, from [API keys](https://platform.openai.com/settings/organization/api-keys).

Then say how your MCP server starts. For example, to share a folder:

| Field | Value |
| --- | --- |
| Command | `npx` |
| Arguments | `-y @modelcontextprotocol/server-filesystem ~/Documents` |

When it is connected, add the tunnel as a connector in ChatGPT's [settings](https://chatgpt.com/#settings/Connectors).

If the Mac doesn't have `tunnel-client`, Tunnelhand downloads the official one (about 30 MB) and checks it against OpenAI's published checksum. One installed with Homebrew is used as it is.

## Questions

**Can several MCP servers share one tunnel?** Not usefully for ChatGPT today. `tunnel-client` can carry several channels in one tunnel, but a ChatGPT connector is given a tunnel, not a channel, and always reaches the main one. Use one tunnel per server. This is what the client's documentation and source say, as of version 0.0.23.

**What happens when I quit?** Your tunnels disconnect, and connect again the next time you open the app. An update of the app leaves them running.

**What does it keep, and where?** Settings are in `~/Library/Application Support/io.github.connect-kai.tunnelhand`, secrets in the Keychain item "Tunnelhand". It sends nothing anywhere: it talks to GitHub for updates, and `tunnel-client` talks to OpenAI.

**How do I remove it?** Quit it, then `brew uninstall --zap --cask tunnelhand`, or move the app to the Bin.

## Build it

Tunnelhand is written in Rust with [NSH](https://nsh.dev). You need Rust, Xcode's command line tools and `nsh` 0.11.1.

```sh
nsh run --target macos    # run it
cargo test                # unit tests
python3 tests/run.py      # the real app and tunnel client against a stand-in for OpenAI's service
scripts/package.sh        # the app for both kinds of Mac, in dist/
```

`tests/run.py` needs `tunnel-client` and uses its own settings and Keychain item, away from yours.

To publish, set the version in `nsh.json` and `Cargo.toml`, describe it in `CHANGELOG.md`, and push a tag such as `v1.2.0`. The [release workflow](.github/workflows/release.yml) does the rest, and lists the secrets that turn on Developer ID signing and notarization.

## Licence

[MIT](LICENSE). The parts it is built from are listed with their licences in [licences/THIRD-PARTY.txt](licences/THIRD-PARTY.txt). Tunnelhand isn't made by or affiliated with OpenAI.
