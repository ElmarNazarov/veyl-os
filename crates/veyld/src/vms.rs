//! Virtual machines, for the user socket only. Agents have no access to them.

use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use veyl_proto::{ErrorBody, ErrorCode, Vm, VmCreate, VmState};

use crate::api::{Nothing, params};
use crate::error::{Error, Result};
use crate::state::StateHandle;

/// libvirt is asked this often, because a system can also stop by itself.
const WATCH_RUNNING: Duration = Duration::from_secs(2);
const WATCH_IDLE: Duration = Duration::from_secs(15);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct One {
    id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stop {
    id: String,
    confirmed: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Delete {
    id: String,
    confirmed: bool,
    delete_disk: bool,
}

pub struct Machines {
    vms: Arc<veyl_vms::Vms>,
    state: StateHandle,
    /// What clients were told last. Only for finding changes.
    told: Mutex<Vec<Vm>>,
}

impl Machines {
    pub fn new(folder: PathBuf, state: StateHandle) -> Self {
        Self {
            vms: Arc::new(veyl_vms::Vms::new(folder)),
            state,
            told: Mutex::default(),
        }
    }

    async fn call<T: Send + 'static>(
        &self,
        work: impl FnOnce(&veyl_vms::Vms) -> std::result::Result<T, ErrorBody> + Send + 'static,
    ) -> Result<T> {
        let vms = self.vms.clone();
        let done = tokio::task::spawn_blocking(move || work(&vms)).await;
        Ok(done.map_err(|e| Error::io("the virtual machine service failed", e))??)
    }

    /// Reads all machines and sends an event for each difference.
    async fn refresh(&self) -> Result<Vec<Vm>> {
        // Held while reading, so that an older answer never comes last.
        let mut told = self.told.lock().await;
        let now = self.call(|vms| vms.list()).await?;
        let changed: Vec<Vm> = now
            .iter()
            .filter(|vm| !told.contains(vm))
            .cloned()
            .collect();
        let removed: Vec<String> = told
            .iter()
            .filter(|old| !now.iter().any(|vm| vm.id == old.id))
            .map(|old| old.id.clone())
            .collect();
        told.clone_from(&now);
        self.state.post(move |s| {
            for vm in changed {
                s.hub.emit("vm.changed", vm);
            }
            for id in removed {
                s.hub.emit("vm.removed", json!({"id": id}));
            }
        });
        Ok(now)
    }

    /// Notices what happens without a request, for example a finished shutdown.
    pub async fn watch(&self) {
        loop {
            let watched = self
                .state
                .call(|s| Ok(s.hub.has_subscribers()))
                .await
                .unwrap_or(false);
            let mut pause = WATCH_IDLE;
            if watched && self.vms.in_use() {
                match self.refresh().await {
                    Ok(vms) if vms.iter().any(|vm| is_active(vm.state)) => pause = WATCH_RUNNING,
                    Ok(_) => {}
                    Err(e) => tracing::warn!("cannot read the virtual machines: {e}"),
                }
            }
            tokio::time::sleep(pause).await;
        }
    }

    async fn change(
        &self,
        id: String,
        change: impl FnOnce(&veyl_vms::Vms, &str) -> std::result::Result<Vm, ErrorBody> + Send + 'static,
    ) -> Result<Value> {
        let vm = self.call(move |vms| change(vms, &id)).await?;
        let _ = self.refresh().await;
        Ok(json!(vm))
    }

    pub async fn answer(&self, method: &str, given: Value) -> Result<Value> {
        use veyl_vms::Vms;
        match method {
            "vms.check" => {
                params::<Nothing>(given)?;
                Ok(json!(self.call(|vms| vms.check()).await?))
            }
            "vms.list" => {
                params::<Nothing>(given)?;
                Ok(json!({"vms": self.refresh().await?}))
            }
            "vms.create" => {
                let new: VmCreate = params(given)?;
                let vm = self.call(move |vms| vms.create(&new)).await?;
                let _ = self.refresh().await;
                Ok(json!(vm))
            }
            "vms.start" => self.change(params::<One>(given)?.id, Vms::start).await,
            "vms.pause" => self.change(params::<One>(given)?.id, Vms::pause).await,
            "vms.resume" => self.change(params::<One>(given)?.id, Vms::resume).await,
            "vms.shutdown" => self.change(params::<One>(given)?.id, Vms::shutdown).await,
            "vms.stop" => {
                let Stop { id, confirmed } = params(given)?;
                check(confirmed)?;
                self.change(id, Vms::stop).await
            }
            "vms.delete" => {
                let Delete {
                    id,
                    confirmed,
                    delete_disk,
                } = params(given)?;
                check(confirmed)?;
                let deleted = self.call(move |vms| vms.delete(&id, delete_disk)).await;
                // Also after an error: the machine may be gone while its disk is not.
                let _ = self.refresh().await;
                Ok(json!({"kept_disk": deleted?}))
            }
            "vms.open" => {
                let One { id } = params(given)?;
                self.call(move |vms| vms.open(&id)).await?;
                Ok(json!({}))
            }
            _ => Err(Error::new(ErrorCode::Unsupported, "unknown method")),
        }
    }
}

fn is_active(state: VmState) -> bool {
    !matches!(state, VmState::Off | VmState::Saved | VmState::Crashed)
}

fn check(confirmed: bool) -> Result<()> {
    if confirmed {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Conflict,
        "this action needs a confirmation",
    ))
}
