# Deotix

**Deotix** is a local-first AI workspace, OpenAI-compatible `/v1` inference proxy, and **Bring-Your-Own-Colab MCP** control node by **Narotech Studio**.

Instead of relying on a single shared cloud backend, Deotix runs locally on your machine (`http://127.0.0.1:8787`) and lets you (or your AI agent via MCP) connect your own Google Colab runtime.

## Quick Start

### Option A: Desktop App (`Deotix.exe`)
1. Download `Deotix-Setup-x64.exe` (or `Deotix-Portable-x64.zip`) from [GitHub Releases](https://github.com/narotechindia-code/Deotix/releases/latest).
2. Launch `Deotix.exe` — both the Home workspace (`/`) and Labs Control Node (`/labs.html`) run locally with automatic GitHub Releases update checks.

### Option B: Local Web Server via `Deotix.bat`
Run `Deotix.bat` in the project directory to start the local server (`http://127.0.0.1:8787`) and open the UI in your default browser.

## Connect Your Own Google Colab via MCP

1. Open `colab/Deotix_BYO_Colab.ipynb` in [Google Colab](https://colab.research.google.com/) and run the setup cell to start Ollama + a Cloudflare Quick Tunnel.
2. Copy the printed `https://*.trycloudflare.com` URL and either:
   - Paste it into **Labs Console** (`http://127.0.0.1:8787/labs.html`) under **BYO-Colab Upstream Connection**, or
   - Let your AI agent connect automatically using [AGENT.md](AGENT.md) and `Deotix.exe --mcp`.
3. Point any OpenAI-compatible client to `http://127.0.0.1:8787/v1`.

## Links
- Website: https://deotix.narotech.in
- Releases: https://github.com/narotechindia-code/Deotix/releases
- Narotech Studio: https://narotech.in
- Contact: contact@narotech.in
