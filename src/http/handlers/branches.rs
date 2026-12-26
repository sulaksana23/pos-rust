use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, invalid};
use serde_json::{Value, json};

use crate::http::middleware::CHOSEN_BRANCH;
use crate::models::setting::TIMEZONES;
use crate::models::{ActivityLog, Branch, StockTransfer, User};

#[laravel::input]
#[validate(authenticated, rules = Self::rules)]
pub struct BranchForm {
    #[validate(required, max_length(100))]
    pub name: String,
    #[validate(max_length(255))]
    pub address: Option<String>,
    #[validate(max_length(30))]
    pub phone: Option<String>,
    #[validate(one_of(["Asia/Jakarta", "Asia/Makassar", "Asia/Jayapura"]))]
    pub timezone: Option<String>,
    #[validate(max_length(255))]
    pub printer_host: Option<String>,
    pub is_active: Option<bool>,
}

impl BranchForm {
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let name = match request.route("branch") {
            Some(_) => Rule::unique(Branch::name).ignore(request.bound::<Branch>().await?.id),
            None => Rule::unique(Branch::name),
        };
        let host = Rule::regex(r"^[A-Za-z0-9.\-:]+$")
            .map_err(|error| laravel::Error::msg(error.to_string()))?
            .message("Alamat IP/host printer tidak valid.");

        Ok(rules.field("name", [name]).field("printer_host", [host]))
    }
}

fn cleaned(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|text| !text.is_empty())
}

pub async fn index() -> laravel::Result<Page> {
    let mut branches: Vec<Value> = Vec::new();

    for branch in Branch::query().order_by(Branch::id).get().await? {
        let staff = User::query()
            .filter(User::branch_id.eq(branch.id) & User::active.eq(true))
            .count()
            .await?;

        branches.push(json!({
            "id": branch.id,
            "name": branch.name,
            "address": branch.address,
            "phone": branch.phone,
            "timezone": branch.timezone,
            "printer_host": branch.printer_host,
            "is_active": branch.is_active,
            "is_main": branch.id == Branch::MAIN,
            "staff": staff,
        }));
    }

    Ok(inertia::render(
        "Branches/Index",
        props! {
            branches,
            timezones => TIMEZONES
                .iter()
                .map(|(value, label)| json!({ "value": value, "label": label }))
                .collect::<Vec<_>>(),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<BranchForm>,
) -> laravel::Result<Redirect> {
    let branch = create!(Branch {
        name: form.name.trim(),
        address: cleaned(&form.address),
        phone: cleaned(&form.phone),
        timezone: cleaned(&form.timezone),
        printer_host: cleaned(&form.printer_host),
    })
    .await?;

    record(
        &user,
        "branch.create",
        format!("Tambah cabang {}", branch.name),
        branch.id,
    )
    .await?;
    inertia::flash("success", format!("{} ditambahkan.", branch.name))?;

    Ok(Redirect::to("/branches"))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    branch: Branch,
    Valid(form): Valid<BranchForm>,
) -> laravel::Result<Redirect> {
    let is_active = form.is_active.unwrap_or(true);

    if !is_active {
        if branch.id == Branch::MAIN {
            invalid!(is_active => "Cabang pertama tidak bisa dinonaktifkan.");
        }

        let staffed = User::query()
            .filter(User::branch_id.eq(branch.id) & User::active.eq(true))
            .exists()
            .await?;

        if staffed {
            invalid!(is_active => "Pindahkan dulu pengguna aktif di cabang ini ke cabang lain.");
        }

        let expecting = StockTransfer::query()
            .filter(
                StockTransfer::on_the_way()
                    & (StockTransfer::to_branch_id.eq(branch.id) | StockTransfer::from_branch_id.eq(branch.id)),
            )
            .exists()
            .await?;

        if expecting {
            invalid!(is_active => "Masih ada kiriman stok cabang ini yang belum diterima.");
        }
    }

    update!(Branch::query().filter(Branch::id.eq(branch.id)) {
        name: form.name.trim(),
        address: cleaned(&form.address),
        phone: cleaned(&form.phone),
        timezone: cleaned(&form.timezone),
        printer_host: cleaned(&form.printer_host),
        is_active,
    })
    .await?;

    record(
        &user,
        "branch.update",
        format!("Ubah cabang {}", form.name.trim()),
        branch.id,
    )
    .await?;
    inertia::flash("success", "Cabang diperbarui.")?;

    Ok(Redirect::to("/branches"))
}

/// Moves an admin to another branch until they switch again or sign out.
pub async fn switch(branch: Branch, request: Request) -> laravel::Result<Redirect> {
    if !branch.is_active {
        laravel::abort!(404);
    }

    request.session()?.put(CHOSEN_BRANCH, branch.id);
    inertia::flash("success", format!("Sekarang membuka {}.", branch.name))?;

    Ok(Redirect::to("/dashboard"))
}

async fn record(user: &User, action: &str, description: String, branch_id: u64) -> laravel::Result<()> {
    ActivityLog::record(
        Some(user.id),
        None,
        action,
        description,
        Some(("branches", branch_id)),
        None,
    )
    .await?;

    Ok(())
}
