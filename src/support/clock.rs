use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::time::tz::TimeZone;
use laravel::time::{Timestamp, ZonedDateTime};

use crate::models::Branch;

/// A branch's local time. The database keeps UTC; this decides which business day a
/// timestamp belongs to and how it reads on screens and receipts.
#[derive(Clone)]
pub struct StoreClock {
    zone: TimeZone,
}

impl StoreClock {
    /// The current branch's clock.
    pub async fn load() -> laravel::Result<Self> {
        Self::at(&Branch::current().await?).await
    }

    pub async fn at(branch: &Branch) -> laravel::Result<Self> {
        Ok(Self {
            zone: TimeZone::get(&branch.local_timezone().await?)?,
        })
    }

    pub fn now(&self) -> ZonedDateTime {
        self.local(laravel::now().timestamp())
    }

    pub fn today(&self) -> Date {
        self.now().date()
    }

    pub fn date_of(&self, at: Timestamp) -> Date {
        self.local(at).date()
    }

    pub fn start_of(&self, date: Date) -> laravel::Result<Timestamp> {
        Ok(date.to_zoned_datetime(self.zone.clone())?.timestamp())
    }

    /// The first moment of `from` and the first moment after `to`.
    pub fn days(&self, from: Date, to: Date) -> laravel::Result<(Timestamp, Timestamp)> {
        Ok((self.start_of(from)?, self.start_of(to.tomorrow()?)?))
    }

    /// Date and time, like `26/12/2026 07:30`.
    pub fn stamp(&self, at: Timestamp) -> String {
        self.local(at).format("%d/%m/%Y %H:%M").to_string()
    }

    /// Day and time without the year, like `26/12 07:30`.
    pub fn short_stamp(&self, at: Timestamp) -> String {
        self.local(at).format("%d/%m %H:%M").to_string()
    }

    /// Time of day, like `07:30`.
    pub fn time(&self, at: Timestamp) -> String {
        self.local(at).format("%H:%M").to_string()
    }

    fn local(&self, at: Timestamp) -> ZonedDateTime {
        at.to_zoned_datetime(self.zone.clone())
    }
}
