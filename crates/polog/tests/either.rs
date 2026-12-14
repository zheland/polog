#![expect(missing_docs, reason = "okay in tests")]
#![allow(unused_crate_dependencies, reason = "okay in tests")]

use either_1::Either;
use polog::{
    ArgsSlot, BaseHandler, Descriptor, Discard, Handler, Level, Logger, SpanIdGenerator,
    log_descriptor_ref,
};
use polog_test_helpers::check_handler;
use polog_test_helpers::panic::catch_unwind_on_thread;
use polog_test_helpers::tracker::Tracker;

#[test]
fn test_either() {
    const BASIC_AND_GEN: &[&str] = &[
        "try_enable",
        "log",
        "try_enable",
        "generate_span_id",
        "enter_span(nested)",
        "exit_span(nested)",
    ];

    let tracker = Tracker::default();

    let handler: Either<Discard, Discard> = Either::Left(Discard);
    let mut logger = Logger::new(handler);

    polog::info!(&mut logger, "Message");
    let span = polog::info_span!(&mut logger, "Span");
    drop(span);

    let handler: Either<Tracker, Discard> = Either::Left(tracker.clone());
    let mut logger = Logger::new(handler);

    polog::info!(&mut logger, "Message");
    let span = polog::info_span!(&mut logger, "Span");
    drop(span);
    assert_eq!(tracker.take_events(), BASIC_AND_GEN);

    polog::trace!(&mut logger, "Message");
    let span = polog::trace_span!(&mut logger, "Span");
    drop(span);
    assert_eq!(tracker.take_events(), BASIC_AND_GEN);
}

#[test]
fn test_either_low_level() {
    const TRACE_DESC: &Descriptor = log_descriptor_ref!(Level::Trace, "Message");

    let span_id_generator = SpanIdGenerator::new();
    let span_id = span_id_generator.generate();

    let tracker = Tracker::default();
    let handler1: Either<Tracker, Tracker> = Either::Left(tracker.clone());
    let handler2: Either<Tracker, Tracker> = Either::Right(tracker.clone());

    for handler in [handler1, handler2] {
        assert_eq!(tracker.take_events(), ["generate_span_id"]);

        handler.log(TRACE_DESC, &mut ArgsSlot(Some(())), None, ());
        handler.enter_span(TRACE_DESC, &mut ArgsSlot(Some(())), None, span_id, ());
        handler.exit_span(TRACE_DESC, span_id, ());
        assert_eq!(
            tracker.take_events(),
            [
                "log",
                "log_static",
                "log_borrowed",
                "log",
                "enter_span(nested)",
                "exit_span(nested)",
                "enter_span_static(nested)",
                "exit_span(nested)",
                "enter_span_borrowed(nested)",
                "exit_span(nested)",
            ]
        );

        handler.enter_span(TRACE_DESC, &mut ArgsSlot(Some(())), None, span_id, ());
        handler.enter_poll_span(TRACE_DESC, span_id, ());
        handler.pending_poll_span(TRACE_DESC, span_id, ());
        handler.enter_poll_span(TRACE_DESC, span_id, ());
        handler.ready_poll_span(TRACE_DESC, span_id, ());
        handler.exit_span(TRACE_DESC, span_id, ());
        assert_eq!(
            tracker.take_events(),
            [
                "enter_span(nested)",
                "enter_poll_span",
                "pending_poll_span",
                "enter_poll_span",
                "ready_poll_span",
                "exit_span(nested)",
            ]
        );

        check_handler::check_basic_handler_fns(&handler);
        drop(tracker.take_events());
    }
}

#[test]
fn test_either_flush_and_panic_predicate() {
    const BUG_DESC: &Descriptor = log_descriptor_ref!(Level::Bug, "Message");

    let tracker = Tracker::default();
    let logger1: Either<Tracker, Tracker> = Either::Left(tracker.clone());
    let logger2: Either<Tracker, Tracker> = Either::Right(tracker.clone());

    for logger in [logger1, logger2] {
        logger.flush_blocking();
        logger.flush_on_panic();
        assert_eq!(
            logger.should_panic_on_bug(BUG_DESC, None),
            cfg!(debug_assertions)
        );
        assert_eq!(
            tracker.take_events(),
            ["flush_blocking", "flush_on_panic", "should_panic_on_bug"]
        );
    }
}

#[test]
fn test_either_panic() {
    const FATAL_DESC: &Descriptor = log_descriptor_ref!(Level::Fatal, "Message");

    let tracker = Tracker::default();
    let logger1: Either<Tracker, Tracker> = Either::Left(tracker.clone());
    let logger2: Either<Tracker, Tracker> = Either::Right(tracker.clone());

    for logger in [logger1, logger2] {
        let _unused = catch_unwind_on_thread(move || {
            logger.panic(FATAL_DESC, None);
        })
        .unwrap_err();
        assert_eq!(tracker.take_events(), ["panic"]);
    }
}
