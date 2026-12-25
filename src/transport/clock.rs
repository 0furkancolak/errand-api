//! Measures how long the steps of an exchange take.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use ureq::Error;
use ureq::unversioned::transport::{ConnectionDetails, Connector, Transport};

/// Where the time went. The parts add up to the whole duration.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Timing {
    /// Everything before the final exchange, when redirects were followed.
    pub redirects: Duration,
    /// Name lookup, connection and TLS.
    pub connect: Duration,
    /// Sending the request and waiting for the headers of the response.
    pub first_byte: Duration,
    /// Receiving and unpacking the body.
    pub download: Duration,
}

/// Sits at the end of the connector chain and remembers when a connection was ready.
#[derive(Debug, Clone, Default)]
pub struct ConnectClock(Arc<Mutex<Option<Instant>>>);

impl ConnectClock {
    pub fn last_connected(&self) -> Option<Instant> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<In: Transport> Connector<In> for ConnectClock {
    type Out = In;

    fn connect(&self, _: &ConnectionDetails, chained: Option<In>) -> Result<Option<In>, Error> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
        Ok(chained)
    }
}

impl Timing {
    /// Measures the final exchange, which began at `began` and gave its headers at `answered`.
    pub fn new(started: Instant, began: Instant, connected: Option<Instant>, answered: Instant) -> Self {
        let connected = connected.unwrap_or(began).clamp(began, answered);
        Self {
            redirects: began - started,
            connect: connected - began,
            first_byte: answered - connected,
            download: answered.elapsed(),
        }
    }

    pub fn total(&self) -> Duration {
        self.redirects + self.connect + self.first_byte + self.download
    }
}
