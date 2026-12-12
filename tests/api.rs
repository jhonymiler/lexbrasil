use laravel::testing::prelude::*;

#[laravel::test]
async fn the_api_reports_laravels_version(app: Application) {
    app.get("/api/version")
        .await
        .assert_ok()
        .assert_json(json!({ "laravel": laravel::VERSION }));
}

#[laravel::test]
async fn the_status_handler_reads_the_sqlite_database(app: Application) {
    app.get("/api/status")
        .await
        .assert_ok()
        .assert_json(json!({ "laravel": laravel::VERSION, "database": "ok", "snapshots": 0 }));
}
