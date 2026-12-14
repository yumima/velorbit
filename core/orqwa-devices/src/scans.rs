//! One scan on the adapter, shared by all who need one (R397): the rider's search, a driver
//! finding its device again after a drop, a driver looking for a pair's missing half. The
//! adapter knows one scan only: started by the first user, stopped by the last, so no user's
//! scan ends another's, and a long look adds no starts to the few that Android allows an app
//! (five in 30 seconds).

use std::sync::Arc;

use btleplug::api::{Central as _, ScanFilter};
use btleplug::platform::Adapter;
use tokio::sync::Mutex;
use tracing::debug;

/// The adapter's scan, shared; clones share it.
#[derive(Clone, Default)]
pub(crate) struct Scans(Arc<Mutex<Users>>);

/// How many use the scan.
#[derive(Debug, Default)]
struct Users(usize);

impl Users {
    /// One more user; whether it is the first, which starts the scan.
    fn join(&mut self) -> bool {
        self.0 += 1;
        self.0 == 1
    }

    /// One user fewer; whether it was the last, which stops the scan.
    fn leave(&mut self) -> bool {
        if self.0 == 0 {
            return false;
        }
        self.0 -= 1;
        self.0 == 0
    }
}

impl Scans {
    /// Uses the scan until the returned guard is dropped, starting it if no one else scans.
    ///
    /// # Errors
    /// The Bluetooth stack's, if the scan cannot start.
    pub(crate) async fn start(&self, adapter: &Adapter) -> Result<Scan, btleplug::Error> {
        let mut users = self.0.lock().await;
        // Counted once started: cancelled mid-start, the count stays as it was.
        if users.0 == 0 {
            adapter.start_scan(ScanFilter::default()).await?;
        }
        users.join();
        Ok(Scan {
            scans: self.clone(),
            adapter: adapter.clone(),
        })
    }
}

/// One use of the shared scan, ended when dropped, also when its user is cancelled mid-wait.
pub(crate) struct Scan {
    scans: Scans,
    adapter: Adapter,
}

impl Drop for Scan {
    fn drop(&mut self) {
        let (scans, adapter) = (self.scans.clone(), self.adapter.clone());
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        runtime.spawn(async move {
            let mut users = scans.0.lock().await;
            if users.leave()
                && let Err(error) = adapter.stop_scan().await
            {
                debug!(%error, "stopping the scan failed");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_user_starts_the_scan_and_only_the_last_stops_it() {
        let mut users = Users::default();
        assert!(users.join(), "the rider's search starts it");
        assert!(!users.join(), "a driver's look shares it");
        assert!(
            !users.leave(),
            "the search ending leaves the look's scan on"
        );
        assert!(users.leave(), "the look ending stops it");
        assert!(
            !users.leave() && users.0 == 0,
            "an extra end changes nothing"
        );
    }
}
