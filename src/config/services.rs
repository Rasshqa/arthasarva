use laravel::config::Section;
use laravel::time::ExactDuration;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Gemini {
    #[env("LLM_PROVIDER", default = "gemini")]
    pub provider: String,

    #[env("GEMINI_API_KEY")]
    pub api_key: Option<String>,

    #[env("GEMINI_MODEL", default = "gemini-2.5-flash")]
    pub model: String,

    #[env("GEMINI_FALLBACK_PROVIDER", default = "gemini")]
    pub fallback_provider: String,

    #[env("GEMINI_FALLBACK_API_KEY")]
    pub fallback_api_key: Option<String>,

    #[env("GEMINI_FALLBACK_MODEL", default = "gemini-2.5-flash-lite")]
    pub fallback_model: String,

    #[env("GEMINI_TEMPERATURE", default = 0.0)]
    pub temperature: f32,

    #[env("GEMINI_TIMEOUT_SECS", seconds, default = 15)]
    pub timeout: ExactDuration,

    #[env("GEMINI_OCR_CONFIDENCE_THRESHOLD", default = 0.85)]
    pub ocr_confidence_threshold: f32,

    #[env("GEMINI_OCR_GOLDEN_CACHE", default = true)]
    pub ocr_golden_cache: bool,

    #[env("LLM_API_BASE")]
    pub openai_api_base: Option<String>,

    #[env("LLM_API_KEY")]
    pub openai_api_key: Option<String>,

    #[env("LLM_MODEL", default = "gpt-4o-mini")]
    pub openai_model: String,
}

#[derive(Debug, Clone, Section)]
pub struct WorkspaceDemo {
    #[env("WORKSPACE_DEMO_TTL_HOURS", default = 24)]
    pub ttl_hours: u64,

    #[env("WORKSPACE_DEMO_RATE_LIMIT_PER_HOUR", default = 20)]
    pub rate_limit_per_hour: u32,
}
