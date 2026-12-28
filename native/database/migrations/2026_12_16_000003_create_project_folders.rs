use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("project_folders", |t| {
            t.id();
            t.text("path");
        })
        .await
}
