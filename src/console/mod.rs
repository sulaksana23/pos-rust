mod backup;
mod inspire;

use laravel::config::Config;
use laravel::schedule::{self, Schedule};

use crate::config::pos::Pos;
use crate::support::clock::StoreClock;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    schedule.command("inspire").hourly();

    let pos = config.section::<Pos>();
    let backup_time = format!("{:0>5}", pos.backup_time.trim());

    // The scheduler runs in UTC, so the shop's own clock decides when the backup is due...
    schedule.command("pos:backup").every_minute().when(move || {
        let backup_time = backup_time.clone();

        async move {
            let clock = StoreClock::load().await?;

            Ok::<_, laravel::Error>(clock.time(laravel::now().timestamp()) == backup_time)
        }
    });
}
