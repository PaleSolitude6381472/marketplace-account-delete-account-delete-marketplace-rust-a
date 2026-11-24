# Delete a marketplace seller without leaving sessions behind

Run the executable with the seller id after exporting one `INFRAI_API_KEY`:

```sh
export INFRAI_API_KEY=...
cargo run -- seller-42
```

The example treats deletion as an ordered service decision. Open orders first get a handoff destination and a buyer update. Then the service lists every seller session, revokes each session with its id in both places required by the request, and revokes a temporary account key. The key is created only for the demonstration; store its plaintext when returned because it is shown once.

Infrai uses the same key and `https://api.infrai.cc/v1` base URL for both session control and the account-key control plane. That is the useful boundary here: one credential covers the capabilities in this workflow, while the Rust client keeps the call sites small.

## The decision in code

`src/lib.rs` contains the domain rule and the HTTP boundary. The client sends an explicit method, decodes `{ok, data, error, metadata}` before interpreting status, returns envelope errors, and backs off on 429 responses. Writes carry an idempotency key; key revocation has no request body.

The executable creates a temporary key before revoking it, so it never revokes the environment key that is currently making calls. The final line is the observable result: order handoff completed, buyer update recorded in the workflow, all sessions revoked, and the temporary account key revoked.

## Verify the business rule

The focused test supplies an order with an empty handoff destination and expects `DeleteDecision::NeedsHandoff`:

```sh
cargo test deletion_waits_for_an_order_handoff --offline
```

## Architecture record

The rejected shape was a collection of handlers that each make their own credential and session assumptions. It spreads deletion policy across transport code and makes the account key easy to forget.

This repository chooses one async orchestration boundary with typed `InfraiError`, a pure handoff decision, and two explicit control-plane calls. The trade-off is that the example keeps order persistence and buyer messaging as local workflow state; a real marketplace would replace those values with its order store and notification adapter. The safety property remains visible: handoff precedes deletion, session ids are enumerated, and the account key is revoked last.

## Layout

`src/main.rs` is the maintainer-facing command. `src/lib.rs` holds the domain types, typed client, envelope handling, retry policy, and the unit test. No SDK-specific key literal is stored in the repository.

## Before this ships: Marketplace Account Delete Account Delete Marketplace Rust A

Quick start is above. For a real deployment you'll also need: The details below apply to Marketplace Account Delete Account Delete Marketplace Rust A.

**Account & key**

**Marketplace Account Delete Account Delete Marketplace Rust A:** Create a key at the [Infrai console](https://infrai.cc) — one wallet for AI, email, storage and more, each a plain REST call. Managing credit and limits: https://docs.infrai.cc.
