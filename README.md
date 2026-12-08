# preflight-miner-config

PREFLIGHT Infrastructure Signals is a Telegraph Protocol miner (Provider). It answers 136 Intents,
reading each answer live at question time from a named public source: TLS handshakes, DNS over two
resolvers, uptime probes, JSON-RPC on 16 chains, ECB FX, SEC filings, NVD CVEs and others.

| | |
|---|---|
| Registration | **6255** on the Telegraph devnode, slug `a1-preflight` ([status](https://devnode.telegraphprotocol.com/api/miners/6255)) |
| Service | **https://telegraph-topaz.vercel.app** ([health](https://telegraph-topaz.vercel.app/health)) |
| Manifest | [`telegraph/miner.yaml`](telegraph/miner.yaml), pinned by commit; the node fetches it from an immutable `raw.githubusercontent.com/.../<commit>/telegraph/miner.yaml` URL and checks its SHA-256 against the registered hash |
| Network | Telegraph devnode, payments in Sepolia test USDC. This is testnet, not production demand. |
| Price | $0.01 per request |

## Try it

No key is needed to call the service directly:

```sh
# TLS certificate check: real handshake, chain and expiry
curl -s "https://telegraph-topaz.vercel.app/ssl-check?domain=github.com"

# Gas price on Base, from public JSON-RPC
curl -s "https://telegraph-topaz.vercel.app/gas-price?chain=base"

# Deterministic comparator (the network's reference scoring rule)
curl -s -X POST https://telegraph-topaz.vercel.app/comparator \
  -H 'content-type: application/json' \
  -d '{"batch":[{"ground_truth_value":100,"miner_value":101,"spec":[2,200]}]}'
```

Every answer carries `found`, `confidence`, a plain-language `reason` naming its source, and the
time it was checked. When a check cannot be made (an input that does not exist, a private address,
a source that is down), the answer says so with `found: false` instead of guessing.

To buy an answer through Telegraph with ranked routing and a payment receipt, follow the tutorial
below. Every endpoint and its parameters are listed in the manifest.

## Tutorial

[Your first paid agent on Telegraph, in 90 lines](examples/first-paid-agent/README.md): pay per request,
check the answer, ask for a second opinion, or hold. It runs on Sepolia test USDC.

## Apps that consume it

These three apps are operated by the same team as this miner. Their use is labelled related party
and is not presented as outside demand.

- Listing Desk: https://telegraph-topaz.vercel.app/desk
- Allocation Agent: https://telegraph-topaz.vercel.app/allocator
- Counterparty Check: https://telegraph-topaz.vercel.app/diligence

Run records with their settlement transactions are in [`evidence/`](evidence/), one folder per date.

## Leaderboard record

#1 by score in 18 consecutive full epochs, 119 to 136 (4 to 7 Dec 2026), with the most intent wins in
17 of them. The per-epoch table for epochs 117 to 140, including the epochs where it placed second,
is in [`evidence/2026-12-08/`](evidence/2026-12-08/README.md) and can be recomputed from the public explorer API.

## History and known limits

- **Hosting moved twice.** The service ran on Vercel (registrations 377, 5113 and 5218) until Vercel suspended the Hobby deployment
  for usage on 2026-11-26 at 11:20 UTC. It served from Netlify as registration 6214 on 27 Nov, moved
  back to Vercel at telegraph-topaz.vercel.app on 28 Nov, and has been registration 6255 since
  2026-11-30 09:12 UTC. Older evidence names earlier URLs; those records are kept as they were. The miner id
  for direct requests (`/engine/v1/ask/20260828`) is unchanged.
- **Model-answered Intents** (summaries, captions, Q&A and similar) use free LLM tiers. When the
  daily quota runs out, the answer says so with `found: false`. Repeated questions are cached for
  up to 24 hours.
- **Uptime** is measured from AWS us-east-2 (Ohio). A question that names places ("from London")
  is also probed from those places on Globalping's public network.

---

## Architecture & System Overview

PREFLIGHT is a live-data oracle miner registered on the Telegraph Protocol network. Every intent is
answered from a named public source read at request time. Model-answered Intents (summaries, Q&A and
similar) use language models grounded in sources, and their answers are cached for up to 6 hours; when
something can't be checked, the answer says so instead of guessing. The scoring of answers is performed by a
deterministic WebAssembly module so any party can reproduce the score from the raw values.

### High-Level Data & Settlement Flow

```mermaid
sequenceDiagram
    autonumber
    actor Buyer as Client / Autonomous Agent
    participant Node as Telegraph Router Node
    participant Chain as Ethereum Sepolia (Diamond 0x72a7…aa08b)
    participant Miner as PREFLIGHT Miner (telegraph-topaz.vercel.app)
    participant Wasm as IMW Comparator (WASM)

    Buyer->>Node: POST /engine/v1/ask (Intent + Parameters)
    Node-->>Buyer: 402 Payment Required (price quote in Sepolia USDC)
    Buyer->>Buyer: Sign an escrow payment (EIP-191) against a prior USDC deposit, or x402
    Buyer->>Node: Resend request with signed payment
    Node->>Miner: Route to endpoint declared in telegraph/miner.yaml
    Miner->>Miner: Fetch live signal from named public source
    Miner-->>Node: Return answer + signal_hash + source citation
    Node->>Chain: Settle escrow charges in the epoch's ledger root
    Node-->>Buyer: Deliver answer (receipt in x-telegraph-receipt header)
    Note over Node,Wasm: Consensus verification round
    Node->>Wasm: imw_score_deterministic(truth, miner, spec)
    Wasm-->>Node: Score 0–10000 (deterministic, reproducible)
```

### How registration #6255 differs from earlier registrations

The service previously ran under registrations 377, 5113 and 5218 on Vercel, then 6214 on Netlify after
Vercel suspended the Hobby deployment on 2026-11-26. It moved back to Vercel (telegraph-topaz) on 28 Nov and
has been registration 6255 since 30 Nov.
The miner ID (`20260828`) and all intent mappings are unchanged — only the `base_url` changed.
Older evidence records in `evidence/` reference the Vercel URLs and are kept as-is.

---

## Core Components

| Component | Path | Description |
|---|---|---|
| **Miner Manifest** | [`telegraph/miner.yaml`](telegraph/miner.yaml) | 136 intents mapped to REST endpoints on `telegraph-topaz.vercel.app`. Commit-pinned and SHA-256 verified on-chain by the Telegraph node before routing. |
| **Comparator WASM** | [`comparator/`](comparator/) | Zero-import `wasm32-unknown-unknown` scoring modules. The reference module scores Exact, AbsTol, and RelTol; per-family builds add a named `preflight.family` custom section. |
| **Agent Example** | [`examples/first-paid-agent/`](examples/first-paid-agent/) | 90-line buyer agent using `@x402/fetch` on Sepolia USDC — demonstrates payment, response verification, second-opinion routing, and HOLD fallback. |
| **Evidence** | [`evidence/`](evidence/) | Timestamped JSON run records with on-chain settlement transaction hashes, one folder per date. |

---

## Supported Signal Families

| Family | Endpoints | Sources |
|---|---|---|
| **TLS / Web Safety** | `/ssl-check`, `/url-scan`, `/url-safe`, `/malware-check` | Live TLS handshake, redirect chain, security headers, threat feeds |
| **DNS** | `/dns` | Cloudflare DoH + Google DoH (dual-resolver) |
| **On-Chain / EVM** | `/gas-price`, `/wallet-balance`, `/tx-lookup`, `/token-supply`, `/onchain-metric`, `/cross-chain` | Public JSON-RPC across 16 chains (Ethereum, Base, Arbitrum, Optimism, Polygon, BNB, Avalanche, Linea, Scroll, Gnosis, zkSync, Blast, Mantle, Celo, Sonic, Unichain) |
| **DeFi / Markets** | `/crypto-price`, `/tvl`, `/liquidity`, `/yield`, `/holders`, `/market-cap` | DefiLlama, public aggregators |
| **Infrastructure** | `/uptime`, `/api-health` | Live probes with per-phase latency |
| **Finance / Macro** | `/fx-rate`, `/stock-price`, `/macro`, `/loan-rate`, `/hashprice` | Named public data sources cited in each answer |
| **Compliance / Risk** | `/sanctions`, `/threat-intel`, `/fraud-risk`, `/transaction-risk`, `/kyc` | Public threat and sanctions feeds |
| **AI / NLP** | `/summarize`, `/translate`, `/fact-check`, `/sentiment`, `/classify`, `/extract`, `/chat` | Free LLM tiers (quota-limited; `found: false` when exhausted) |
| **Deterministic Scoring** | `/comparator`, `/comparator/<FAMILY>` | WASM module — Exact (0), AbsTol (1), RelTol (2), PassFail (3) |
