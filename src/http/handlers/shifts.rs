use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::{Value, json};

use crate::actions::drawer;
use crate::models::{ActivityLog, Branch, CashDirection, CashierShift, CashierShiftMovement, User};
use crate::support::clock::StoreClock;
use crate::support::money;

#[laravel::input]
#[validate(authenticated)]
pub struct OpenShiftForm {
    #[validate(required, min_value(0), max_value(1_000_000_000))]
    pub opening_cash: i64,
}

#[laravel::input]
#[validate(authenticated)]
pub struct MovementForm {
    #[validate(required)]
    pub direction: CashDirection,
    #[validate(required, min_value(1), max_value(1_000_000_000))]
    pub amount: i64,
    #[validate(required, max_length(255))]
    pub note: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CloseShiftForm {
    #[validate(required, min_value(0), max_value(1_000_000_000))]
    pub counted_cash: i64,
    #[validate(max_length(255))]
    pub note: Option<String>,
}

fn row(shift: &CashierShift, clock: &StoreClock) -> Value {
    json!({
        "id": shift.id,
        "cashier": shift.user.name,
        "opened_at": clock.stamp(shift.opened_at),
        "closed_at": shift.closed_at.map(|at| clock.stamp(at)),
        "opening_cash": shift.opening_cash,
        "expected_cash": shift.expected_cash,
        "counted_cash": shift.counted_cash,
        "difference": shift.difference,
    })
}

fn authorize(user: &User, shift: &CashierShift) -> laravel::Result<()> {
    if !user.is_admin() && shift.user_id != user.id {
        laravel::abort!(403, "Shift ini milik kasir lain.");
    }

    Ok(())
}

/// Admins see every cashier's shifts; cashiers see their own.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let clock = StoreClock::load().await?;
    let mut shifts = CashierShift::query()
        .filter(CashierShift::branch_id.eq(Branch::current_id()))
        .with(CashierShift::user);

    if !user.is_admin() {
        shifts = shifts.filter(CashierShift::user_id.eq(user.id));
    }

    let shifts = shifts
        .order_by(CashierShift::opened_at.desc())
        .order_by(CashierShift::id.desc())
        .paginate(15)
        .await?
        .with_query_string()
        .map(|shift| row(&shift, &clock));
    let current = drawer::open_shift_of(user.id).await?.map(|shift| {
        json!({
            "id": shift.id,
            "opened_at": clock.stamp(shift.opened_at),
            "opening_cash": shift.opening_cash,
        })
    });

    Ok(inertia::render("Shifts/Index", props! { shifts, current }))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<OpenShiftForm>,
) -> laravel::Result<Redirect> {
    let shift = db::transaction(async |_| {
        User::query()
            .filter(User::id.eq(user.id))
            .lock_for_update()
            .first_or_fail()
            .await?;

        if drawer::open_shift_of(user.id).await?.is_some() {
            invalid!(opening_cash => "Anda masih punya shift yang belum ditutup.");
        }

        create!(CashierShift {
            branch_id: Branch::current_id(),
            user_id: user.id,
            opened_at: laravel::now().timestamp(),
            opening_cash: form.opening_cash,
        })
        .await
    })
    .await?;

    inertia::flash("success", "Shift dibuka. Selamat bekerja!")?;

    Ok(Redirect::to(format!("/shifts/{}", shift.id)))
}

pub async fn show(Authenticated(user): Authenticated<User>, shift: CashierShift) -> laravel::Result<Page> {
    authorize(&user, &shift)?;

    let clock = StoreClock::load().await?;
    let shift = CashierShift::query()
        .filter(CashierShift::id.eq(shift.id))
        .with((CashierShift::user, CashierShift::movements))
        .first_or_fail()
        .await?;
    let mut payload = row(&shift, &clock);

    payload["note"] = json!(shift.note);
    payload["movements"] = shift
        .movements
        .iter()
        .map(|movement| {
            json!({
                "id": movement.id,
                "direction": movement.direction,
                "amount": movement.amount,
                "note": movement.note,
                "created_at": clock.short_stamp(movement.created_at),
            })
        })
        .collect();
    payload["totals"] = if shift.closed_at.is_some() {
        json!({
            "cash_sales": shift.cash_sales,
            "cash_debt_payments": shift.cash_debt_payments,
            "cash_refunds": shift.cash_refunds,
            "cash_expenses": shift.cash_expenses,
            "cash_in": shift.cash_in,
            "cash_out": shift.cash_out,
            "expected_cash": shift.expected_cash,
        })
    } else {
        let totals = drawer::shift_totals(&shift, laravel::now().timestamp()).await?;

        json!({
            "cash_sales": totals.takings.cash_sales,
            "cash_debt_payments": totals.takings.cash_debt_payments,
            "cash_refunds": totals.takings.cash_refunds,
            "cash_expenses": totals.cash_expenses,
            "cash_in": totals.cash_in,
            "cash_out": totals.cash_out,
            "expected_cash": totals.expected_cash,
        })
    };

    Ok(inertia::render("Shifts/Show", props! { shift => payload }))
}

/// Records cash put into or taken out of the drawer during the shift.
pub async fn store_movement(
    Authenticated(user): Authenticated<User>,
    shift: CashierShift,
    Valid(form): Valid<MovementForm>,
) -> laravel::Result<Redirect> {
    authorize(&user, &shift)?;

    db::transaction(async |_| {
        lock_open(shift.id).await?;

        create!(CashierShiftMovement {
            cashier_shift_id: shift.id,
            user_id: user.id,
            direction: form.direction,
            amount: form.amount,
            note: form.note.trim(),
        })
        .await
    })
    .await?;

    inertia::flash("success", "Uang laci tercatat.")?;

    Ok(Redirect::to(format!("/shifts/{}", shift.id)))
}

pub async fn close(
    Authenticated(user): Authenticated<User>,
    shift: CashierShift,
    input: ValidRequest<CloseShiftForm>,
) -> laravel::Result<Redirect> {
    authorize(&user, &shift)?;

    let (form, request) = input.into_parts();
    let ip = request.ip().to_string();
    let note = form.note.as_deref().map(str::trim).filter(|note| !note.is_empty());

    let difference = db::transaction(async |_| {
        let locked = lock_open(shift.id).await?;
        let closed_at = laravel::now().timestamp();
        let totals = drawer::shift_totals(&locked, closed_at).await?;
        let difference = form.counted_cash - totals.expected_cash;

        update!(CashierShift::query().filter(CashierShift::id.eq(locked.id)) {
            closed_at: Some(closed_at),
            closed_by: Some(user.id),
            cash_sales: totals.takings.cash_sales,
            cash_debt_payments: totals.takings.cash_debt_payments,
            cash_refunds: totals.takings.cash_refunds,
            cash_expenses: totals.cash_expenses,
            cash_in: totals.cash_in,
            cash_out: totals.cash_out,
            expected_cash: totals.expected_cash,
            counted_cash: form.counted_cash,
            difference,
            note,
        })
        .await?;

        ActivityLog::record(
            Some(user.id),
            Some(&ip),
            "shift.close",
            format!("Tutup shift #{} (selisih {})", locked.id, money::rupiah(difference)),
            Some(("cashier_shifts", locked.id)),
            Some(json!({
                "expected_cash": totals.expected_cash,
                "counted_cash": form.counted_cash,
                "difference": difference,
            })),
        )
        .await?;

        Ok(difference)
    })
    .await?;

    let result = match difference {
        0 => "Uang di laci sesuai.".to_owned(),
        over if over > 0 => format!("Uang di laci lebih {}.", money::rupiah(over)),
        short => format!("Uang di laci kurang {}.", money::rupiah(short.abs())),
    };
    inertia::flash("success", format!("Shift ditutup. {result}"))?;

    Ok(Redirect::to(format!("/shifts/{}", shift.id)))
}

async fn lock_open(shift_id: u64) -> laravel::Result<CashierShift> {
    let shift = CashierShift::query()
        .filter(CashierShift::id.eq(shift_id))
        .lock_for_update()
        .first_or_fail()
        .await?;

    if shift.closed_at.is_some() {
        invalid!(shift => "Shift ini sudah ditutup.");
    }

    Ok(shift)
}
