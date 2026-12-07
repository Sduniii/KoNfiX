# CLI Tools & AI Integrations

[← Back to README](../README.md)

## KoNfiX KNX Sniffer & Transparent ETS6 Proxy (`knx_sniffer`)

A standalone CLI diagnostic utility and transparent tunnel proxy built from [knx_sniffer.rs](../crates/knx-core/src/bin/knx_sniffer.rs):

* **Autonomous Live Bus Monitoring:** Connects over KNXnet/IP Secure (Diffie-Hellman + AES-128-CCM) to any KNX IP gateway and decodes source IA, destination GA/IA, TPCI, APCI (`GroupValue_Write`, `PropertyValue_Read`, `Memory_Write`, etc.), and parameter hex dumps in color-coded terminal output.
* **Persistent Capture Log:** Writes synchronous traces to `~/.konfix/ets_debug_capture.log`.
* **Dynamic Discovery & Credentials:** Resolves gateway targets via CLI arguments, `--gw <IP[:PORT]>`, `KONFIX_GATEWAY_IP`, or active project; detects local interface IP via kernel UDP routing (`--local-ip` override); resolves keyrings and passwords via CLI flags, env vars, or `~/.konfix/` / `/data/`.
* **Transparent ETS6 Proxy (UDP & TCP Port 3671):** Allows ETS 6 to tunnel through KoNfiX (`KoNfiX KNX Tunnel Proxy`) with proper Device Management (`0x03`) / Tunneling (`0x04`) CRD handling and Core v2 `SEARCH_REQUEST_EXTENDED` (`0x020B`) discovery.

### Usage Examples

```bash
# Dynamically connect to a KNX IP gateway (IP or IP:PORT)
cargo run --bin knx_sniffer -- 192.168.1.50

# Filter by address and pass custom keyring credentials
cargo run --bin knx_sniffer -- 192.168.1.50 --filter 1.1.11 --keyring my.knxkeys --pass secret

# Configure gateway via environment variable
KONFIX_GATEWAY_IP=192.168.1.50 cargo run --bin knx_sniffer

# List all CLI options
cargo run --bin knx_sniffer -- --help
```

### Run via Docker Compose (`sniffer` profile)

Runs in `network_mode: host` for KNXnet/IP multicast and ETS proxy support:

```bash
docker compose --profile sniffer run --rm sniffer 192.168.1.50
docker compose --profile sniffer run --rm sniffer 192.168.1.50 --filter 1.1.11
KONFIX_GATEWAY_IP=192.168.1.50 docker compose --profile sniffer run --rm sniffer
```

---

## Model Context Protocol (MCP) & AI Integration

* **Native MCP Server ([tools/knx-mcp](../tools/knx-mcp)):** Exposes 9 standardized KNX tools for Claude Desktop, Cursor, Gemini CLI, and compatible MCP clients.
* **Semantic Group Address Resolution:** Inspect project topology, read/update device parameters, search catalogs, and trigger bus actions using natural language instead of memorizing numeric group addresses.
* **Ready-to-Use Config Snippet:** Available directly inside the app via **Settings → MCP**.
