use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde_json::json;

use crate::models::{Branch, Expense, ExpenseCategory, PaymentMethod, User};

#[laravel::query]
pub struct ExpenseFilters {
    #[validate(max_length(100))]
    pub q: Option<String>,
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub category: Option<ExpenseCategory>,
    pub method: Option<PaymentMethod>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ExpenseForm {
    #[validate(required)]
    pub date: String,
    pub category: ExpenseCategory,
    #[validate(required, max_length(255))]
    pub description: String,
    #[validate(required, min_value(1), max_value(1_000_000_000))]
    pub amount: i64,
    #[validate(one_of([PaymentMethod::Cash, PaymentMethod::Qris, PaymentMethod::Transfer, PaymentMethod::Card]))]
    pub payment_method: Option<PaymentMethod>,
    #[validate(max_length(255))]
    pub note: Option<String>,
}

impl ExpenseForm {
    fn parsed_date(&self) -> laravel::Result<Date> {
        match self.date.trim().parse::<Date>() {
            Ok(date) => Ok(date),
            Err(_) => {
                laravel::validation::invalid!(date => "Tanggal beban tidak valid.");
            }
        }
    }

    fn cleaned_note(&self) -> Option<String> {
        self.note
            .clone()
            .map(|note| note.trim().to_owned())
            .filter(|note| !note.is_empty())
    }
}

fn categories() -> Vec<serde_json::Value> {
    ExpenseCategory::CHOICES
        .into_iter()
        .map(|category| json!({ "value": category, "label": category.label() }))
        .collect()
}

fn methods() -> Vec<serde_json::Value> {
    PaymentMethod::CHOICES
        .into_iter()
        .map(|method| json!({ "value": method, "label": method.label() }))
        .collect()
}

pub async fn index(Query(filters): Query<ExpenseFilters>) -> laravel::Result<Page> {
    let (from, to) = match (filters.from, filters.to) {
        (Some(from), Some(to)) if from > to => (Some(to), Some(from)),
        (from, to) => (from, to),
    };

    let query = || {
        let mut query = Expense::query().filter(Expense::branch_id.eq(Branch::current_id()));

        if let Some(term) = filters.q.as_deref().map(str::trim).filter(|term| !term.is_empty()) {
            query = query.filter(Expense::description.contains(term));
        }

        if let Some(from) = from {
            query = query.filter(Expense::date.ge(from));
        }

        if let Some(to) = to {
            query = query.filter(Expense::date.le(to));
        }

        if let Some(category) = filters.category {
            query = query.filter(Expense::category.eq(category));
        }

        if let Some(method) = filters.method {
            query = query.filter(Expense::payment_method.eq(method));
        }

        query
    };

    let matching: Vec<Expense> = query().get().await?;
    let total: i64 = matching.iter().map(|expense| expense.amount).sum();
    let cash: i64 = matching
        .iter()
        .filter(|expense| expense.is_cash())
        .map(|expense| expense.amount)
        .sum();

    let summary = json!({
        "count": matching.len(),
        "total": total,
        "cash": cash,
        "non_cash": total - cash,
    });

    let expenses = query()
        .with(Expense::user)
        .order_by(Expense::date.desc())
        .order_by(Expense::id.desc())
        .paginate(15)
        .await?
        .with_query_string()
        .map(|expense| {
            json!({
                "id": expense.id,
                "date": expense.date.to_string(),
                "category": expense.category,
                "category_label": expense.category_label(),
                "description": expense.description,
                "amount": expense.amount,
                "payment_method": expense.payment_method,
                "payment_method_label": expense.payment_method.label(),
                "note": expense.note,
                "cashier": expense.user.name,
            })
        });

    Ok(inertia::render(
        "Expenses/Index",
        props! {
            expenses,
            summary,
            from => from.map(|date| date.to_string()),
            to => to.map(|date| date.to_string()),
            q => filters.q,
            category => filters.category,
            method => filters.method,
            categories => categories(),
            methods => methods(),
        },
    ))
}

pub async fn create() -> laravel::Result<Page> {
    Ok(inertia::render(
        "Expenses/Create",
        props! {
            categories => categories(),
            methods => methods(),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<ExpenseForm>,
) -> laravel::Result<Redirect> {
    let date = form.parsed_date()?;

    create!(Expense {
        branch_id: Branch::current_id(),
        date,
        category: form.category,
        description: form.description.trim(),
        amount: form.amount,
        payment_method: form.payment_method.unwrap_or(PaymentMethod::Cash),
        note: form.cleaned_note(),
        user_id: user.id,
    })
    .await?;

    inertia::flash("success", "Beban operasional berhasil dicatat.")?;

    Ok(Redirect::to("/expenses"))
}

pub async fn edit(expense: Expense) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Expenses/Edit",
        props! {
            expense => json!({
                "id": expense.id,
                "date": expense.date.to_string(),
                "category": expense.category,
                "description": expense.description,
                "amount": expense.amount,
                "payment_method": expense.payment_method,
                "note": expense.note,
            }),
            categories => categories(),
            methods => methods(),
        },
    ))
}

pub async fn update(expense: Expense, Valid(form): Valid<ExpenseForm>) -> laravel::Result<Redirect> {
    let date = form.parsed_date()?;

    update!(Expense::query().filter(Expense::id.eq(expense.id)) {
        date,
        category: form.category,
        description: form.description.trim(),
        amount: form.amount,
        payment_method: form.payment_method.unwrap_or(PaymentMethod::Cash),
        note: form.cleaned_note(),
    })
    .await?;

    inertia::flash("success", "Beban operasional berhasil diperbarui.")?;

    Ok(Redirect::to("/expenses"))
}

pub async fn destroy(expense: Expense) -> laravel::Result<Redirect> {
    Expense::query().filter(Expense::id.eq(expense.id)).delete().await?;

    inertia::flash("success", "Beban operasional berhasil dihapus.")?;

    Ok(Redirect::to("/expenses"))
}
