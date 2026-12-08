//! The list of the assistants installed, asked of the assistant host on the session bus. The
//! host starts when nobody owns its name (the bus activates it).

use crate::bus::{ToAbsence, because, connect};
use agent_acp_dbus::AgentProxy;
use base_time::deadline::within;
use settings_app_link::assistant::AssistantLink;
use settings_app_link::bus::BusSource;
use settings_app_link::{Deadline, peer};
use settings_app_model::{Absence, AgentChoice, Work, agent_choices_of};

/// The assistants the host lists.
async fn agents(bus: &BusSource) -> Result<Vec<AgentChoice>, Absence> {
    let connection = connect(bus).await?;
    let asked = async {
        let host = AgentProxy::new(&connection).await?;
        host.agents().await
    };
    let rows = within(Deadline::READ, peer::ASSISTANT, asked)
        .await
        .map_err(because(Absence::Failed))?
        .map_err(|e| e.absence())?;
    Ok(agent_choices_of(rows))
}

/// The assistant host on the bus it is built over.
#[derive(Debug)]
pub struct OnBus(pub BusSource);

impl AssistantLink for OnBus {
    fn agents(&self) -> Work<'_, Result<Vec<AgentChoice>, Absence>> {
        Box::pin(agents(&self.0))
    }
}
