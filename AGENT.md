# AGENT.md — Connecting a User's Google Colab Server to Deotix via MCP

This repository is designed so any AI coding agent (Antigravity, Claude Code, Cursor, Codex, etc.) can help a user connect **their own Google Colab compute** to the local **Deotix** server (`http://127.0.0.1:8787`) via **MCP**.

## 1. Register the Deotix MCP Server

Point your MCP client to the `deotix.exe` binary (or `cargo run -- --mcp`):

```json
{
  "mcpServers": {
    "deotix": {
      "command": "Deotix.exe",
      "args": ["--mcp"]
    }
  }
}
```

Or use the HTTP JSON-RPC endpoint when Deotix is already running:
`POST http://127.0.0.1:8787/mcp`

## 2. Available MCP Tools

| Tool | Purpose |
| :--- | :--- |
| `deotix_get_colab_script` | Returns the exact Colab cell commands (Ollama + tunnel) for the user to run in their own Colab notebook. |
| `deotix_set_upstream` | Connects Deotix to the user's Colab tunnel `url` (HTTPS) and optional `api_key`. |
| `deotix_get_status` | Verifies active upstream URL, local OpenAI endpoint (`http://127.0.0.1:8787/v1`), active model, and `num_ctx`. |
| `deotix_list_models` | Lists all Ollama models pulled on the user's Colab server. |
| `deotix_switch_model` | Activates a specific model and unloads others from upstream memory. |
| `deotix_set_context` | Adjusts `num_ctx` (`512`–`131072`) and `max_tokens` in real time. |

## 3. Agent Connection Playbook

1. Call `deotix_get_status` to check if an upstream Colab URL is already connected.
2. If not connected, call `deotix_get_colab_script` (or instruct the user to open `colab/Deotix_BYO_Colab.ipynb` in Google Colab, select GPU/T4 runtime, and run the cell).
3. Ask the user for (or extract from their active Colab output) the printed `https://*.trycloudflare.com` tunnel URL.
4. Call `deotix_set_upstream` with `{ "url": "https://<tunnel>.trycloudflare.com" }`.
5. Call `deotix_list_models` to confirm the upstream is reachable, then call `deotix_switch_model` to activate their chosen model.
6. Confirm the user can now open `http://127.0.0.1:8787/labs.html` (or use `http://127.0.0.1:8787/v1` as any OpenAI-compatible client Base URL).
