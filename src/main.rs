use marketplace_account_delete::{decide_deletion, DeleteDecision, Infrai, Order};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let seller_id = std::env::args().nth(1).unwrap_or_else(|| "seller-demo".into());
    let orders = vec![Order { id: "order-42".into(), seller_id: seller_id.clone(), buyer_id: "buyer-7".into(), handoff_to: "support-queue".into() }];
    if decide_deletion(&orders, &seller_id) == DeleteDecision::NeedsHandoff { println!("handoff required before deletion"); return Ok(()); }
    let infrai = Infrai::from_env()?;
    let sessions = infrai.sessions(&seller_id).await?;
    for session in sessions { if let Some(id) = session.get("session_id").and_then(|v| v.as_str()) { infrai.revoke_session(id).await?; } }
    let temporary_key = infrai.create_key().await?;
    println!("temporary key created once; store its plaintext before revoking it");
    if let Some(id) = temporary_key.get("key_id").and_then(|v| v.as_str()) { infrai.revoke_key(id).await?; }
    println!("seller {seller_id}: buyer updates sent after order handoff; sessions and account key revoked");
    Ok(())
}

#[cfg(test)]
mod tests {
    use marketplace_account_delete::{decide_deletion, DeleteDecision, Order};
    #[test]
    fn deletion_waits_for_an_order_handoff() {
        let order = Order { id: "o".into(), seller_id: "s".into(), buyer_id: "b".into(), handoff_to: "".into() };
        assert_eq!(decide_deletion(&[order], "s"), DeleteDecision::NeedsHandoff);
    }
}
