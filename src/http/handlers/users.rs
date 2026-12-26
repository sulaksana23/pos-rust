use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, invalid};
use serde::Serialize;
use serde_json::{Value, json};

use crate::models::{ActivityLog, Branch, Role, User};
use crate::support::clock::StoreClock;

#[laravel::query]
#[derive(Serialize)]
pub struct UserFilters {
    #[validate(max_length(100))]
    pub q: Option<String>,
    pub role: Option<Role>,
}

#[laravel::input]
#[validate(authenticated, rules = Self::rules)]
pub struct StoreUserForm {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(required, lowercase, email, max_length(255), unique(User::email))]
    pub email: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
    #[validate(required, one_of([Role::Admin, Role::Kasir]))]
    pub role: Role,
    pub active: Option<bool>,
    pub branch_id: Option<u64>,
}

impl StoreUserForm {
    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules.field("branch_id", [active_branch()]))
    }
}

#[laravel::input]
#[validate(authenticated, rules = Self::rules)]
pub struct UpdateUserForm {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(required, lowercase, email, max_length(255))]
    pub email: String,
    #[validate(password, confirmed)]
    pub password: Option<Password>,
    #[validate(required, one_of([Role::Admin, Role::Kasir]))]
    pub role: Role,
    pub active: Option<bool>,
    pub branch_id: Option<u64>,
}

impl UpdateUserForm {
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let existing: Option<User> = match request.route("user") {
            Some(_) => Some(request.bound().await?),
            None => None,
        };

        let email = match &existing {
            Some(user) => Rule::unique(User::email).ignore(user.id),
            None => Rule::unique(User::email),
        };

        Ok(rules.field("email", [email]).field("branch_id", [active_branch()]))
    }
}

fn active_branch() -> laravel::validation::Exists {
    Rule::exists(Branch::id)
        .filter(Branch::active())
        .message("Pilih cabang yang masih aktif.")
}

async fn branches() -> laravel::Result<Vec<Value>> {
    Ok(Branch::query()
        .filter(Branch::active())
        .order_by(Branch::id)
        .get()
        .await?
        .iter()
        .map(|branch| json!({ "id": branch.id, "name": branch.name }))
        .collect())
}

/// Application users with how many sales each one rang up.
pub async fn index(Query(filters): Query<UserFilters>) -> laravel::Result<Page> {
    let clock = StoreClock::load().await?;
    let search = filters
        .q
        .as_deref()
        .map(str::trim)
        .filter(|term| !term.is_empty())
        .map(str::to_owned);

    let query = || {
        let mut query = User::query();

        if let Some(term) = search.clone() {
            query = query.filter(User::name.contains(&term) | User::email.contains(&term));
        }

        if let Some(role) = filters.role {
            query = query.filter(User::role.eq(role));
        }

        query
    };

    let users = query()
        .with(User::branch)
        .with_count(User::transactions)
        .order_by(User::name)
        .paginate(10)
        .await?
        .with_query_string()
        .map(|user| {
            json!({
                "id": user.id,
                "name": user.name,
                "email": user.email,
                "role": user.role,
                "role_label": user.role.label(),
                "active": user.active,
                "branch": user.branch.name,
                "transactions_count": user.transactions.count(),
                "created_at": clock.date_of(user.created_at).format("%d/%m/%Y").to_string(),
            })
        });

    let summary = json!({
        "total": User::query().count().await?,
        "admin": User::query().filter(User::role.eq(Role::Admin)).count().await?,
        "kasir": User::query().filter(User::role.eq(Role::Kasir)).count().await?,
        "inactive": User::query().filter(User::active.eq(false)).count().await?,
    });

    Ok(inertia::render(
        "Users/Index",
        props! {
            users,
            summary,
            q => search,
            role => filters.role,
        },
    ))
}

pub async fn create() -> laravel::Result<Page> {
    Ok(inertia::render(
        "Users/Create",
        props! {
            roles => roles(),
            branches => branches().await?,
        },
    ))
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<StoreUserForm>,
) -> laravel::Result<Redirect> {
    let active = form.active.unwrap_or(true);

    let user = create!(User {
        name: form.name.trim(),
        email: &form.email,
        password: &form.password,
        role: form.role,
        active,
        branch_id: form.branch_id.unwrap_or_else(Branch::current_id),
    })
    .await?;

    ActivityLog::record(
        Some(actor.id),
        None,
        "user.create",
        format!("Tambah pengguna {} ({})", user.name, user.role.label().to_lowercase()),
        Some(("users", user.id)),
        Some(json!({ "email": user.email, "role": user.role })),
    )
    .await?;

    inertia::flash("success", "Pengguna berhasil ditambahkan.")?;

    Ok(Redirect::to("/users"))
}

pub async fn edit(user: User) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Users/Edit",
        props! {
            user => json!({
                "id": user.id,
                "name": user.name,
                "email": user.email,
                "role": user.role,
                "active": user.active,
                "branch_id": user.branch_id,
            }),
            roles => roles(),
            branches => branches().await?,
        },
    ))
}

pub async fn update(
    Authenticated(actor): Authenticated<User>,
    user: User,
    Valid(form): Valid<UpdateUserForm>,
) -> laravel::Result<Redirect> {
    let active = form.active.unwrap_or(true);

    if user.id == actor.id && (form.role != Role::Admin || !active) {
        invalid!(role => "Anda tidak dapat menurunkan peran atau menonaktifkan akun sendiri.");
    }

    let mut changed: Vec<&str> = Vec::new();
    let mut before: serde_json::Map<String, Value> = serde_json::Map::new();

    if user.name != form.name.trim() {
        changed.push("name");
        before.insert("name".to_owned(), json!(user.name));
    }

    if user.email != form.email {
        changed.push("email");
        before.insert("email".to_owned(), json!(user.email));
    }

    if user.role != form.role {
        changed.push("role");
        before.insert("role".to_owned(), json!(user.role));
    }

    if user.active != active {
        changed.push("active");
        before.insert("active".to_owned(), json!(user.active));
    }

    let branch_id = form.branch_id.unwrap_or(user.branch_id);

    if user.branch_id != branch_id {
        changed.push("branch_id");
        before.insert("branch_id".to_owned(), json!(user.branch_id));
    }

    if form.password.is_some() {
        changed.push("password");
    }

    if let Some(password) = &form.password {
        update!(User::query().filter(User::id.eq(user.id)) {
            name: form.name.trim(),
            email: &form.email,
            role: form.role,
            active,
            branch_id,
            password,
        })
        .await?;
    } else {
        update!(User::query().filter(User::id.eq(user.id)) {
            name: form.name.trim(),
            email: &form.email,
            role: form.role,
            active,
            branch_id,
        })
        .await?;
    }

    if !changed.is_empty() {
        let mut after: serde_json::Map<String, Value> = serde_json::Map::new();

        if changed.contains(&"name") {
            after.insert("name".to_owned(), json!(form.name.trim()));
        }
        if changed.contains(&"email") {
            after.insert("email".to_owned(), json!(form.email));
        }
        if changed.contains(&"role") {
            after.insert("role".to_owned(), json!(form.role));
        }
        if changed.contains(&"active") {
            after.insert("active".to_owned(), json!(active));
        }

        ActivityLog::record(
            Some(actor.id),
            None,
            "user.update",
            format!("Ubah pengguna {}", form.name.trim()),
            Some(("users", user.id)),
            Some(json!({ "changed": changed, "before": before, "after": after })),
        )
        .await?;
    }

    inertia::flash("success", "Pengguna berhasil diperbarui.")?;

    Ok(Redirect::to("/users"))
}

pub async fn destroy(Authenticated(actor): Authenticated<User>, user: User) -> laravel::Result<Redirect> {
    if user.id == actor.id {
        inertia::flash("error", "Anda tidak dapat menghapus akun sendiri.")?;

        return Ok(Redirect::to("/users"));
    }

    if user.transactions().exists().await? {
        inertia::flash(
            "error",
            format!(
                "Pengguna {} sudah punya transaksi. Nonaktifkan saja agar tidak bisa masuk.",
                user.name
            ),
        )?;

        return Ok(Redirect::to("/users"));
    }

    ActivityLog::record(
        Some(actor.id),
        None,
        "user.delete",
        format!("Hapus pengguna {}", user.name),
        None,
        Some(json!({ "email": user.email, "role": user.role })),
    )
    .await?;

    user.delete().await?;

    inertia::flash("success", "Pengguna berhasil dihapus.")?;

    Ok(Redirect::to("/users"))
}

fn roles() -> Vec<Value> {
    [Role::Admin, Role::Kasir]
        .into_iter()
        .map(|role| json!({ "value": role, "label": role.label() }))
        .collect()
}
