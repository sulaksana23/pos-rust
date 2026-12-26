use laravel::context;
use laravel::db::Condition;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::Setting;

const CURRENT: &str = "branch_id";

/// One shop location. Empty details fall back to the shop settings.
#[model]
pub struct Branch {
    pub id: u64,
    pub name: String,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub timezone: Option<String>,
    pub printer_host: Option<String>,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Branch {
    /// The branch every shop starts with.
    pub const MAIN: u64 = 1;

    pub fn active() -> Condition {
        Branch::is_active.eq(true)
    }

    /// Makes the rest of this request work in the given branch.
    pub fn enter(id: u64) {
        context::add_hidden(CURRENT, id);
    }

    pub fn current_id() -> u64 {
        context::get_hidden(CURRENT).unwrap_or(Branch::MAIN)
    }

    pub async fn current() -> laravel::Result<Branch> {
        Branch::query()
            .filter(Branch::id.eq(Branch::current_id()))
            .first_or_fail()
            .await
    }

    pub async fn has_several() -> laravel::Result<bool> {
        Ok(Branch::query().filter(Branch::active()).count().await? > 1)
    }

    /// The address on receipts, led by the branch name once there are several branches.
    pub async fn current_address() -> laravel::Result<String> {
        let branch = Branch::current().await?;
        let address = match branch.address {
            Some(address) => address,
            None => Setting::get("store_address").await?.unwrap_or_default(),
        };

        if !Branch::has_several().await? {
            return Ok(address);
        }

        Ok([branch.name, address]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", "))
    }

    pub async fn current_phone() -> laravel::Result<String> {
        Ok(match Branch::current().await?.phone {
            Some(phone) => phone,
            None => Setting::get("store_phone").await?.unwrap_or_default(),
        })
    }

    pub async fn current_printer_host() -> laravel::Result<String> {
        match Branch::current().await?.printer_host {
            Some(host) => Ok(host),
            None => Setting::printer_host().await,
        }
    }

    pub async fn local_timezone(&self) -> laravel::Result<String> {
        match &self.timezone {
            Some(timezone) => Ok(timezone.clone()),
            None => Setting::timezone().await,
        }
    }
}

#[factory(Branch)]
pub struct BranchFactory;

impl BranchFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Branch> {
        create!(Branch {
            name: format!("Cabang {}", fake.unique().alphanumeric(8)),
        })
    }
}
