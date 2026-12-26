use laravel::db::Condition;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::str;
use laravel::time::Timestamp;

#[model]
pub struct DiningTable {
    pub id: u64,
    #[default]
    pub branch_id: u64,
    pub number: String,
    pub public_token: Option<String>,
    pub capacity: Option<i64>,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl DiningTable {
    pub fn active() -> Condition {
        DiningTable::is_active.eq(true)
    }

    pub fn new_token() -> String {
        str::random(32)
    }

    pub fn label(&self) -> String {
        format!("Meja {}", self.number)
    }

    /// Relative URL of the customer self-order page for this table.
    pub fn order_path(&self) -> String {
        format!("/order/{}", self.public_token.clone().unwrap_or_default())
    }
}

#[factory(DiningTable)]
pub struct DiningTableFactory;

impl DiningTableFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<DiningTable> {
        create!(DiningTable {
            number: format!("T{}", laravel::str::random(6)),
            public_token: DiningTable::new_token(),
        })
    }

    pub fn numbered(self, number: impl Into<String>) -> Self {
        let number = number.into();
        self.state(move |table, _| table.number(&number))
    }

    pub fn inactive(self) -> Self {
        self.state(|table, _| table.is_active(false))
    }
}
