#![expect(missing_docs, reason = "okay in examples")]
#![expect(clippy::unwrap_used, reason = "okay in examples")]

use core::time::Duration;
use std::sync::Arc;

use either::Either;
use parking_lot::RwLock;
use polog::{Logger, PollInstrument};
use polog_util::bridges::log_0_4::LogBridge;
use polog_util::bridges::slog_2::SlogBridge;
use polog_util::bridges::tracing_0_1::TracingBridge;

fn main() {
    let preset = std::env::args().nth(1);
    let filter = std::env::args().nth(2);
    let handler = new_logger_handler(preset.as_deref(), filter.as_deref());
    let logger = Logger::new_concrete(handler);

    LogBridge::new(logger.detached_root())
        .try_install_global()
        .unwrap();
    TracingBridge::new(logger.detached_root())
        .try_install_global()
        .unwrap();
    let slog = SlogBridge::new(logger.detached_root()).into_slog_logger();
    let logger = logger.into_erased();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    polog::info!(&logger, "Tokio Runtime Started");

    rt.block_on(app(&logger, &slog));

    logger.flush_blocking();
}

#[inline]
async fn app(logger: &Logger, slog: &slog::Logger) {
    let logger = polog::info_span!(logger; @fn);

    polog::info!(&logger, "Information Message"; key = "value");
    polog::warn!(&logger, "Warning Message"; 123, 234, 345);
    polog::error!(&logger, "Error Message"; ? ("a", 'b', 3, true), 1 - 2);

    nested(&logger, 3);

    let handle1 = std::thread::spawn({
        let logger = logger.detached();
        move || sync_fn(&logger, 1, 2)
    });

    let handle2 = std::thread::spawn({
        let logger = logger.detached();
        move || sync_fn(&logger, 3, 4)
    });

    handle1.join().unwrap();
    handle2.join().unwrap();

    let _guard = polog::debug_span!(&logger, "Movable Owned Guard");

    let handle1 = tokio::task::spawn({
        let logger = logger.detached();
        async move { async_fn(&logger, "foo").await }
    });

    let handle2 = tokio::task::spawn({
        let logger = logger.detached();
        async move { async_fn(&logger, "abcdefghi").await }
    });

    handle1.await.unwrap();
    handle2.await.unwrap();

    let deferred = polog::trace_span!(&logger, "Instrumented In Place");
    { (|logger| async move { async_fn(&logger, "something").await }).poll_instrument(deferred) }
        .await;

    let deferred = polog::trace_span!(&logger, "Instrumented Detached");
    tokio::task::spawn({
        (|logger| async move { async_fn(&logger, "uh").await }).poll_instrument(deferred)
    })
    .await
    .unwrap();

    foreign(&logger, slog);

    sanitized(&logger);
}

#[inline]
fn nested(logger: &Logger, remained: u32) {
    let logger = polog::debug_span!(logger; @fn, remained);
    polog::trace!(&logger, "Message in Nested Function"; remained);

    if let Some(remained) = remained.checked_sub(1) {
        nested(&logger, remained);
    }
}

fn foreign(logger: &Logger, slog_logger: &slog::Logger) {
    let logger = polog::debug_span!(logger; @fn);
    logger.flush_blocking();

    log::info!(a = 1, b = 2; "`log::info!`");
    log::info!(c = 3, d = 4; "`log::info!`");

    tracing::event!(tracing::Level::INFO, "`tracing::event!`");
    let span = tracing::info_span!("`tracing::info_span!` Span A", e = 5, f = 6);
    {
        let _guard = span.enter();
        tracing::event!(tracing::Level::INFO, "`tracing::event!` In A");
    }
    {
        let _guard = span.enter();
        tracing::event!(
            tracing::Level::INFO,
            g = 7,
            h = 8,
            "`tracing::event!`` In A",
        );

        let span = tracing::info_span!("`tracing::info_span!` Nested Span B", i = 9, j = 10);
        {
            let _guard = span.enter();
            tracing::event!(tracing::Level::INFO, "`tracing::event!` In B");
        }
        {
            let _guard = span.enter();
            tracing::event!(
                tracing::Level::INFO,
                message = "another message arg",
                "`tracing::event! tail arg` In B",
            );
        }
    }
    drop(span);

    slog::info!(slog_logger, "slog::info!"; "k" => 11, "l" => 12);
    {
        let slog_logger = slog_logger.new(slog::o!("m" => 13, "n" => 14));
        slog::info!(slog_logger, "slog::info!"; "o" => 15, "p" => 16);
    }
}

fn sanitized(logger: &Logger) {
    let logger = polog::debug_span!(
        logger,
        target: "abc\x7fdef",
        "Check\x7f sanitization\x07.";
        "key\x7f\r." = "value\x7f\r.",
        "\x1b[34mANSI\x1b[0m",
    );
    polog::debug!(
        &logger,
        target: "abc\x7fdef",
        "A\x7f B\x07.";
        "key\x7f\r." = "value\x7f\r.",
        "\x1b[34mANSI\x1b[0m" = "\x1b[34mANSI\x1b[0m",
    );
}

#[expect(clippy::arithmetic_side_effects, reason = "never overflows")]
#[inline]
fn sync_fn(logger: &Logger, param1: u32, param2: u32) {
    let logger = polog::debug_span!(logger; @fn, param1, param2);
    polog::trace!(&logger, "Message in Sync Function"; sum = param1 + param2);
}

#[inline]
async fn async_fn(logger: &Logger, param: &str) {
    let logger = polog::debug_span!(logger; @fn, :t param);
    polog::trace!(&logger, "First Message in Async Function"; len = param.len());
    tokio::task::yield_now().await;
    polog::trace!(&logger, "Second Message in Async Function"; len = param.len());
}

#[inline]
fn new_logger_handler(
    preset: Option<&str>,
    filter: Option<&str>,
) -> impl 'static + polog::Handler<()> + polog_util::ExternalHandler<()> {
    let filter = polog_util::FilterRules::parse(filter.unwrap_or("trace"))
        .unwrap()
        .to_owning();

    let backend = new_logger_backend(preset);

    let (handler, service) = polog_util::new_offloader(
        backend,
        polog_util::OffloaderCapacity::Bounded(8192),
        polog_util::OffloaderBackpressurePolicy::DROP_NEWEST,
        Some(Duration::from_millis(1)), // Flush_interval.
        |_, ev: !| match ev {},         // Custom_handler.
    );

    let _handle = service.spawn();

    let handler = polog_util::Filter::new(handler, filter);

    // Optionally use can wrap handler into enrichers.
    // If wrapped, the log events would enriched by the time on caller side.
    // If not wrapped, the time would be captured by the backend handler.
    polog_util::Enricher::new(handler, polog_util::SystemTimeEnricherFn)
}

#[inline]
fn new_logger_backend(
    preset: Option<&str>,
) -> pologger::Pologger<impl 'static + pologger::Formatter> {
    enum Formatter {
        Text,
        Json,
    }
    enum Format {
        Compact,
        SpanPath,
        CompactAndPoll,
        SpanPathAndPoll,
    }

    let (formatter, format) = match preset {
        Some("text-compact") | None => (Formatter::Text, Format::Compact),
        Some("text-span-path") => (Formatter::Text, Format::SpanPath),
        Some("text-compact-poll") => (Formatter::Text, Format::CompactAndPoll),
        Some("text-span-path-poll") => (Formatter::Text, Format::SpanPathAndPoll),

        Some("ndjson-compact") => (Formatter::Json, Format::Compact),
        Some("ndjson-span-path") => (Formatter::Json, Format::SpanPath),
        Some("ndjson-compact-poll") => (Formatter::Json, Format::CompactAndPoll),
        Some("ndjson-span-path-poll") => (Formatter::Json, Format::SpanPathAndPoll),

        #[expect(clippy::panic, reason = "okay in examples")]
        Some(other) => panic!("Unknown format {other}"),
    };

    let formatter = match formatter {
        Formatter::Text => Either::Left(pologger::TextFormatter::stderr(
            pologger::TextFormatterFlags::default(),
            pologger::ColorizePreset::Auto,
        )),
        Formatter::Json => Either::Right(pologger::NdJsonFormatter::stderr()),
    };

    let config = match format {
        Format::Compact => pologger::LoggerConfig::compact(),
        Format::SpanPath => pologger::LoggerConfig::compact_span_path(),
        Format::CompactAndPoll => pologger::LoggerConfig::compact().with_task_poll_events(),
        Format::SpanPathAndPoll => {
            pologger::LoggerConfig::compact_span_path().with_task_poll_events()
        }
    };

    pologger::Pologger::new(formatter, Arc::new(RwLock::new(config)))
}
