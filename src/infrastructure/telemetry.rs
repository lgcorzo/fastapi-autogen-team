use opentelemetry::trace::TracerProvider;
use opentelemetry::KeyValue;
use opentelemetry_otlp::WithExportConfig;
use opentelemetry_sdk::trace::SdkTracerProvider;
use opentelemetry_sdk::Resource;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

pub fn normalize_traces_endpoint(endpoint: &str) -> String {
    let trimmed = endpoint.trim_end_matches('/');
    if trimmed.ends_with("/v1/traces") {
        trimmed.to_string()
    } else if trimmed.ends_with("/v1") {
        format!("{trimmed}/traces")
    } else {
        format!("{trimmed}/v1/traces")
    }
}

pub fn init_telemetry(app_name: &str, endpoint: &str) -> anyhow::Result<()> {
    let resource = Resource::builder_empty()
        .with_attributes([KeyValue::new("service.name", app_name.to_string())])
        .build();

    let traces_endpoint = normalize_traces_endpoint(endpoint);

    let exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_http()
        .with_endpoint(traces_endpoint)
        .build()?;

    let provider = SdkTracerProvider::builder()
        .with_batch_exporter(exporter)
        .with_resource(resource)
        .build();

    let tracer = provider.tracer(app_name.to_string());

    let telemetry = tracing_opentelemetry::layer().with_tracer(tracer);

    tracing_subscriber::registry()
        .with(EnvFilter::from_default_env().add_directive(tracing::Level::INFO.into()))
        .with(telemetry)
        .with(tracing_subscriber::fmt::layer())
        .init();

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::normalize_traces_endpoint;

    #[test]
    fn normalizes_bare_host_url() {
        assert_eq!(
            normalize_traces_endpoint("http://localhost:4318"),
            "http://localhost:4318/v1/traces"
        );
    }

    #[test]
    fn normalizes_trailing_slashes() {
        assert_eq!(
            normalize_traces_endpoint("http://localhost:4318///"),
            "http://localhost:4318/v1/traces"
        );
        assert_eq!(
            normalize_traces_endpoint("http://localhost:4318/v1/"),
            "http://localhost:4318/v1/traces"
        );
        assert_eq!(
            normalize_traces_endpoint("http://localhost:4318/v1/traces/"),
            "http://localhost:4318/v1/traces"
        );
    }

    #[test]
    fn normalizes_v1_suffix() {
        assert_eq!(
            normalize_traces_endpoint("http://localhost:4318/v1"),
            "http://localhost:4318/v1/traces"
        );
    }

    #[test]
    fn preserves_v1_traces_suffix() {
        assert_eq!(
            normalize_traces_endpoint("http://localhost:4318/v1/traces"),
            "http://localhost:4318/v1/traces"
        );
    }
}
