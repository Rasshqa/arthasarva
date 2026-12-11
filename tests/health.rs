use app::config::services::{Gemini, WorkspaceDemo};
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_health_endpoint_responds_with_ok(app: Application) {
    app.get("/up").await.assert_ok();
}

#[laravel::test]
fn arthasarva_service_configs_load_safe_defaults(_app: Application) {
    let config = laravel::config();
    let gemini = config.section::<Gemini>();
    let demo = config.section::<WorkspaceDemo>();

    assert_eq!(gemini.provider, "gemini");
    assert_eq!(gemini.temperature, 0.0);
    assert_eq!(gemini.ocr_confidence_threshold, 0.85);
    assert!(gemini.ocr_golden_cache);
    assert_eq!(demo.ttl_hours, 24);
}
