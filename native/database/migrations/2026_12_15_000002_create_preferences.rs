use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("preferences", |t| {
            t.id();
            t.text("terminal");
            t.text("editor");
        })
        .await
}
