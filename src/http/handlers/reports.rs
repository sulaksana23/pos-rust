use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::actions::reports;
use crate::support::clock::StoreClock;

#[laravel::query]
#[derive(Serialize)]
pub struct ReportFilters {
    pub from: Option<Date>,
    pub to: Option<Date>,
}

/// Range from the query, defaulting to the current month and capped to one year.
async fn date_range(filters: &ReportFilters) -> laravel::Result<(Date, Date)> {
    let clock = StoreClock::load().await?;
    let today = clock.today();
    let mut from = filters.from.unwrap_or_else(|| today.first_of_month());
    let mut to = filters.to.unwrap_or(today);

    if from > to {
        std::mem::swap(&mut from, &mut to);
    }

    let earliest = to.minus(365.days());

    if from < earliest {
        from = earliest;
    }

    Ok((from, to))
}

pub async fn index(Query(filters): Query<ReportFilters>) -> laravel::Result<Page> {
    let (from, to) = date_range(&filters).await?;
    let report = reports::sales_report(from, to).await?;

    Ok(inertia::render(
        "Reports/Index",
        props! {
            summary => report["summary"].clone(),
            daily => report["daily"].clone(),
            chartDays => report["chartDays"].clone(),
            dailyTotal => report["dailyTotal"].clone(),
            topProducts => report["topProducts"].clone(),
            byCategory => report["byCategory"].clone(),
            byOrderType => report["byOrderType"].clone(),
            byCashier => report["byCashier"].clone(),
            byPaymentMethod => report["byPaymentMethod"].clone(),
            expensesByCategory => report["expensesByCategory"].clone(),
            byBranch => reports::by_branch(from, to).await?,
            from => from.to_string(),
            to => to.to_string(),
        },
    ))
}

pub async fn cash_flow(Query(filters): Query<ReportFilters>) -> laravel::Result<Page> {
    let (from, to) = date_range(&filters).await?;
    let report = reports::cash_flow(from, to).await?;

    Ok(inertia::render(
        "Reports/CashFlow",
        props! {
            summary => report["summary"].clone(),
            daily => report["daily"].clone(),
            byMethod => report["byMethod"].clone(),
            byCategory => report["byCategory"].clone(),
            from => from.to_string(),
            to => to.to_string(),
        },
    ))
}

pub async fn export(Query(filters): Query<ReportFilters>) -> laravel::Result<Response> {
    let (from, to) = date_range(&filters).await?;
    let rows = reports::export_rows(from, to).await?;

    let headers: Vec<String> = reports::EXPORT_HEADERS
        .iter()
        .map(|header| (*header).to_owned())
        .collect();
    let mut csv = String::from('\u{feff}');
    csv.push_str(&reports::csv_line(&headers));
    csv.push('\n');

    for row in rows {
        csv.push_str(&reports::csv_line(&row));
        csv.push('\n');
    }

    let filename = format!(
        "laporan-penjualan-{}-{}.csv",
        from.format("%Y%m%d"),
        to.format("%Y%m%d")
    );

    Ok(csv.with_headers([
        ("content-type", "text/csv; charset=UTF-8".to_owned()),
        ("content-disposition", format!("attachment; filename=\"{filename}\"")),
    ]))
}
