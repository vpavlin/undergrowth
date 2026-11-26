# Logos APIs for networked play (research, 2026-11-26)

Sources: `corpetty/logos-module-atlas` (Basecamp 0.3.2 pins), `logos-blockchain/logos-blockchain@0c0c99b`, `vpavlin/logos-skills`.

## Blockchain (Bedrock L1) — `blockchain_module` 0.3.x
- Runs a full node in-process. Useful methods: `get_time_info`, `get_cryptarchia_info` (tip, slot), `get_blocks(from_slot, to_slot)`, `get_block_events`, `get_channel_state(channel_id_hex)`, `wallet_fund_tx(request_json)`, `submit_signed_transaction(signed_tx_json)`; events `newBlock`, `processedBlock`, `libBlock`.
- **Channels** (`core/src/mantle/channel.rs`, `ops/channel/*`): a channel has `accredited_keys` (Ed25519), a configuration threshold, a `tip_message` (each message names its parent), and **round-robin sequencing** among the keys with a `posting_timeframe` and `posting_timeout` (slots).
- **InscriptionOp** `{channel_id, inscription: bytes, parent: MsgId, signer}` writes arbitrary bytes into a channel, ordered after `parent`.
- **ChannelConfigOp** `{channel, parent, keys, posting_timeframe, posting_timeout, configuration_threshold, transfer_threshold}`; reconfiguring needs `configuration_threshold` signatures.
- Not exposed by the module as a convenience call: building/signing an inscription transaction. Our Rust core can build Mantle ops with the node's own crates (`lb-core`) and submit via `wallet_fund_tx` + `submit_signed_transaction` — **to verify**.

## LEZ — `lez_core`
- In flux: two incompatible lines (0.4.3 legacy / 0.5.x), testnet recently reset. Deploying a custom zkVM program is possible but heavy and a moving target. Not needed if channels suffice.

## Delivery — `delivery_module`
- `createNode`, `start`, `subscribe(topic)`, `send(topic, bytes)`, `messageReceived` event, reliable channels (`channelCreate/Send`), `storeQuery` (use with care), RLN state. Best-effort broadcast; no agreement.

## Storage — `storage_module`
- `init/start`, `uploadUrl/uploadInit/Chunk/Finalize` → CID, download by CID; host-owned node on Basecamp 0.3. For snapshots and the archive.

## Open questions
1. Slot duration on testnet (`get_time_info` → `slot_duration_ms`) — sets day length in slots.
2. Maximum inscription size per era.
3. Fees for inscriptions and how a Basecamp user funds them (testnet faucet / PoW rewards).
4. Can `submit_signed_transaction` accept a tx we build with `lb-core`, and is `lb-core` reasonable to link into a module?
5. Channel creation: the first `ChannelConfigOp` — who pays, and how the channel id is derived.
