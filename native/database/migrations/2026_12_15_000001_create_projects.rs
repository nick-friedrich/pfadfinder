use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("projects", |t| {
            t.id();
            t.text("path").unique();
            t.text("stack");
            t.text("git");
            t.boolean("present");
        })
        .await?;
    tx.schema()
        .create("visits", |t| {
            t.id();
            t.foreign_id("project_id").constrained();
            t.big_integer("opened_at");
        })
        .await
}
