//! `bardo-agent`: the host of outside coding agents on the session bus; see `agent_acp_bin::run`.

use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    Box::pin(agent_acp_bin::run(std::env::args().skip(1), |key: &str| {
        std::env::var(key).ok()
    }))
    .await
}
