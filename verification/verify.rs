// Adapted from bboxy450-singularity https://github.com/bboxy450/bboxy450-singularity/blob/93db52c77be2383172ad9d827a6f8f25f779bd47/crates/bbt-yarn/examples/verify.rs
// Credit reuse accurately https://github.com/bboxy450/bboxy450-den/blob/main/ATTRIBUTION.md
mod den_inbox;
mod dispatch;
mod subscription;
mod snapshot;
use bbt_yarn::model::corpus::export;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::path::Path::new("target/formal");
    std::fs::create_dir_all(root)?;
    let mut manifest = String::new();
    for (model, expected) in [
        (den_inbox::DenInbox::model(), "pass"),
        (den_inbox::BrokenDenInbox::model(), "safety"),
        (dispatch::Dispatch::model(), "pass"),
        (dispatch::BrokenDispatch::model(), "safety"),
        (dispatch::Handoff::model(), "pass"),
        (dispatch::BrokenHandoff::model(), "safety"),
        (snapshot::Snapshot::model(), "pass"),
        (snapshot::BrokenSnapshot::model(), "safety"),
        (subscription::Subscription::model(), "pass"),
        (subscription::BrokenSubscription::model(), "safety"),
    ] {
        export(model, expected, root, &mut manifest)?;
    }
    std::fs::write(root.join("manifest.tsv"), manifest)?;
    Ok(())
}
