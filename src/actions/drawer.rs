use laravel::time::Timestamp;

use crate::models::{
    Branch, CashDirection, CashierShift, CashierShiftMovement, DebtPayment, Expense, PaymentMethod, PurchasePayment,
    Transaction, TransactionPayment, TransactionReturn, TransactionStatus,
};
use crate::support::clock::StoreClock;

/// Money taken at the counter between two moments.
pub struct Takings {
    pub cash_sales: i64,
    pub non_cash_sales: i64,
    pub credit_sales: i64,
    pub cash_debt_payments: i64,
    pub cash_refunds: i64,
    pub transaction_count: i64,
}

/// Counts from `start` up to but not including `end`, for one cashier or for everyone.
pub async fn takings(start: Timestamp, end: Timestamp, cashier: Option<u64>) -> laravel::Result<Takings> {
    let mut sales = Transaction::query()
        .filter(Transaction::branch_id.eq(Branch::current_id()))
        .filter(
            Transaction::status.eq(TransactionStatus::Completed)
                & Transaction::created_at.ge(start)
                & Transaction::created_at.lt(end),
        );
    let mut returns = TransactionReturn::query()
        .filter(TransactionReturn::branch_id.eq(Branch::current_id()))
        .filter(TransactionReturn::created_at.ge(start) & TransactionReturn::created_at.lt(end));
    let mut debt_payments = DebtPayment::query()
        .filter(DebtPayment::branch_id.eq(Branch::current_id()))
        .filter(
            DebtPayment::method.eq(PaymentMethod::Cash)
                & DebtPayment::created_at.ge(start)
                & DebtPayment::created_at.lt(end),
        );

    if let Some(cashier) = cashier {
        sales = sales.filter(Transaction::user_id.eq(cashier));
        returns = returns.filter(TransactionReturn::user_id.eq(cashier));
        debt_payments = debt_payments.filter(DebtPayment::user_id.eq(cashier));
    }

    let sales: Vec<Transaction> = sales.get().await?;
    let sale_ids: Vec<u64> = sales.iter().map(|sale| sale.id).collect();
    let payments: Vec<TransactionPayment> = TransactionPayment::query()
        .filter(TransactionPayment::transaction_id.is_in(&sale_ids))
        .get()
        .await?;
    let paid = |matches: fn(PaymentMethod) -> bool| -> i64 {
        payments
            .iter()
            .filter(|payment| matches(payment.method))
            .map(|payment| payment.amount)
            .sum()
    };
    let change: i64 = sales.iter().map(|sale| sale.change).sum();

    let returns: Vec<TransactionReturn> = returns.get().await?;
    let returned_ids: Vec<u64> = returns.iter().map(|row| row.transaction_id).collect();
    let returned_sales: Vec<Transaction> = Transaction::query()
        .filter(Transaction::id.is_in(&returned_ids))
        .get()
        .await?;
    let cash_refunds = returns
        .iter()
        .filter_map(|row| {
            let sale = returned_sales.iter().find(|sale| sale.id == row.transaction_id)?;

            Some(row.cash_refund(sale.payment_method))
        })
        .sum();

    Ok(Takings {
        cash_sales: paid(|method| method == PaymentMethod::Cash) - change,
        non_cash_sales: paid(|method| !matches!(method, PaymentMethod::Cash | PaymentMethod::Credit)),
        credit_sales: paid(|method| method == PaymentMethod::Credit),
        cash_debt_payments: debt_payments.sum(DebtPayment::amount).await?.unwrap_or(0),
        cash_refunds,
        transaction_count: sales.len() as i64,
    })
}

pub struct ShiftTotals {
    pub takings: Takings,
    pub cash_expenses: i64,
    pub cash_in: i64,
    pub cash_out: i64,
    pub expected_cash: i64,
}

/// What a cashier's drawer should hold at `end`.
pub async fn shift_totals(shift: &CashierShift, end: Timestamp) -> laravel::Result<ShiftTotals> {
    let clock = StoreClock::load().await?;
    let takings = takings(shift.opened_at, end, Some(shift.user_id)).await?;
    let (first_day, last_day) = (clock.date_of(shift.opened_at), clock.date_of(end));

    // Backdated entries are bookkeeping for another day, not money from this drawer.
    let expenses = Expense::query()
        .filter(Expense::branch_id.eq(Branch::current_id()))
        .filter(
            Expense::payment_method.eq(PaymentMethod::Cash)
                & Expense::user_id.eq(shift.user_id)
                & Expense::created_at.ge(shift.opened_at)
                & Expense::created_at.lt(end)
                & Expense::date.ge(first_day)
                & Expense::date.le(last_day),
        )
        .sum(Expense::amount)
        .await?
        .unwrap_or(0);
    let supplier_payments = PurchasePayment::query()
        .filter(PurchasePayment::branch_id.eq(Branch::current_id()))
        .filter(
            PurchasePayment::payment_method.eq(PaymentMethod::Cash)
                & PurchasePayment::user_id.eq(shift.user_id)
                & PurchasePayment::created_at.ge(shift.opened_at)
                & PurchasePayment::created_at.lt(end)
                & PurchasePayment::paid_at.ge(first_day)
                & PurchasePayment::paid_at.le(last_day),
        )
        .sum(PurchasePayment::amount)
        .await?
        .unwrap_or(0);

    let movements: Vec<CashierShiftMovement> = CashierShiftMovement::query()
        .filter(CashierShiftMovement::cashier_shift_id.eq(shift.id))
        .get()
        .await?;
    let moved = |direction: CashDirection| -> i64 {
        movements
            .iter()
            .filter(|movement| movement.direction == direction)
            .map(|movement| movement.amount)
            .sum()
    };

    let cash_expenses = expenses + supplier_payments;
    let (cash_in, cash_out) = (moved(CashDirection::In), moved(CashDirection::Out));

    Ok(ShiftTotals {
        expected_cash: shift.opening_cash + takings.cash_sales + takings.cash_debt_payments + cash_in
            - takings.cash_refunds
            - cash_expenses
            - cash_out,
        takings,
        cash_expenses,
        cash_in,
        cash_out,
    })
}

pub async fn open_shift_of(user_id: u64) -> laravel::Result<Option<CashierShift>> {
    CashierShift::query()
        .filter(CashierShift::branch_id.eq(Branch::current_id()))
        .filter(CashierShift::user_id.eq(user_id) & CashierShift::closed_at.is_null())
        .first()
        .await
}
