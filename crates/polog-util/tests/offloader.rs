#![expect(missing_docs, reason = "okay in tests")]
#![allow(unused_crate_dependencies, reason = "okay in tests")]
#![expect(clippy::unwrap_used, reason = "okay in tests")]

use core::ops::ControlFlow;
use core::time::Duration;
use std::time::Instant;
use std::{format, vec};

use polog::{
    BaseHandler, Descriptor, Handler, Level, LevelFilter, LogArgsSlot, Logger, SpanIdGenerator,
    log_descriptor_ref,
};
use polog_test_helpers::panic::catch_unwind_on_thread;
use polog_util::filters::MaxLevel;
use polog_util::{
    BaseExternalHandler, Filter, OffloaderBackpressurePolicy, OffloaderCapacity, OffloaderHandle,
    OffloaderService, new_offloader,
};
use polog_util_test_helpers::check_external_handler::check_external_handler_fns;
use polog_util_test_helpers::tracker::Tracker;

#[expect(clippy::type_complexity, reason = "okay in tests")]
#[inline]
fn new_test_offloader(
    tracker: Tracker,
) -> (
    OffloaderHandle<(), !>,
    OffloaderService<Tracker, (), !, impl FnMut(&mut Tracker, !) -> ControlFlow<(), ()>>,
) {
    new_offloader(
        tracker,
        OffloaderCapacity::Unbounded,
        OffloaderBackpressurePolicy::Block,
        None,
        |_, ev: !| match ev {},
    )
}

#[test]
fn test_offloader_forward() {
    let tracker = Tracker::default();
    let (handler, service) = new_test_offloader(tracker.clone());
    let logger = Logger::new(handler.clone());
    let worker = service.spawn().unwrap();

    polog::info!(&logger, "Message");
    logger.flush_blocking();
    assert_eq!(
        tracker.take_events(),
        &["try_enable", "log_static", "flush_blocking"]
    );

    let span = polog::info_span!(&logger, "Span");
    span.handler().flush_blocking();
    assert_eq!(
        tracker.take_events(),
        &["try_enable", "enter_span_static(nested)", "flush_blocking"]
    );

    drop(span);
    logger.flush_blocking();
    assert_eq!(
        tracker.take_events(),
        ["exit_span(nested)", "flush_blocking"]
    );

    logger.flush_blocking();
    logger.flush_on_panic();
    assert_eq!(tracker.take_events(), ["flush_blocking", "flush_on_panic"]);

    handler.stop();
    worker.join().unwrap();
}

#[test]
fn test_offloader_disabled_span() {
    let tracker = Tracker::default();
    let filtered = Filter::new(tracker.clone(), MaxLevel(LevelFilter::Info));
    let (handler, service) = new_offloader(
        filtered.clone(),
        OffloaderCapacity::Unbounded,
        OffloaderBackpressurePolicy::Block,
        None,
        |_, ev: !| match ev {},
    );
    let logger = Logger::new(handler.clone());
    let worker = service.spawn().unwrap();

    let span = polog::debug_span!(&logger, "Span");
    drop(span);
    logger.flush_blocking();
    assert_eq!(tracker.take_events(), ["flush_blocking"]);

    let span = polog::info_span!(&logger, "Span");
    drop(span);
    logger.flush_blocking();
    assert_eq!(
        tracker.take_events(),
        [
            "try_enable",
            "enter_span_static(nested)",
            "exit_span(nested)",
            "flush_blocking"
        ]
    );

    handler.stop();
    worker.join().unwrap();
}

#[test]
fn test_offloader_low_level() {
    const INFO_DESC: &Descriptor = log_descriptor_ref!(Level::Info, "Message");

    let tracker = Tracker::default();
    let (handler, service) = new_test_offloader(tracker.clone());
    let worker = service.spawn().unwrap();

    let span_id_generator = SpanIdGenerator::new();
    let span_id = span_id_generator.generate();

    let _ = handler.is_enabled(INFO_DESC);
    handler.flush_blocking();
    assert_eq!(tracker.take_events(), ["flush_blocking",]);

    handler.log(INFO_DESC, &mut LogArgsSlot(Some(())), None, ());
    handler.enter_span(INFO_DESC, &mut LogArgsSlot(Some(())), None, span_id, ());
    handler.exit_span(INFO_DESC, span_id, ());
    handler.flush_blocking();

    assert_eq!(
        tracker.take_events(),
        [
            "try_enable",
            "log_static",
            "try_enable",
            "log_static",
            "try_enable",
            "enter_span_static(nested)",
            "exit_span(nested)",
            "try_enable",
            "enter_span_static(nested)",
            "exit_span(nested)",
            "flush_blocking",
        ]
    );

    handler.enter_span(INFO_DESC, &mut LogArgsSlot(Some(())), None, span_id, ());
    handler.enter_poll_span(INFO_DESC, span_id, ());
    handler.pending_poll_span(INFO_DESC, span_id, ());
    handler.enter_poll_span(INFO_DESC, span_id, ());
    handler.ready_poll_span(INFO_DESC, span_id, ());
    handler.exit_span(INFO_DESC, span_id, ());
    handler.flush_blocking();
    handler.flush_on_panic();

    assert_eq!(
        tracker.take_events(),
        [
            "try_enable",
            "enter_span_static(nested)",
            "enter_poll_span",
            "pending_poll_span",
            "enter_poll_span",
            "ready_poll_span",
            "exit_span(nested)",
            "flush_blocking",
            "flush_on_panic",
        ],
    );

    handler.stop();
    worker.join().unwrap();
}

#[test]
fn test_offloader_should_panic_on_bug_default() {
    const BUG_DESC: &Descriptor = log_descriptor_ref!(Level::Bug, "Bug message");

    let tracker = Tracker::default();
    tracker.set_should_panic_on_bug(Some(false));
    let (handler, service) = new_test_offloader(tracker.clone());
    let worker = service.spawn().unwrap();

    assert!(!tracker.should_panic_on_bug(BUG_DESC, None));
    assert_eq!(tracker.take_events(), ["should_panic_on_bug"]);

    assert_eq!(
        handler.should_panic_on_bug(BUG_DESC, None),
        cfg!(debug_assertions),
    );

    // Tracker was not asked.
    assert_eq!(tracker.take_events(), [""; 0]);

    drop(handler);
    worker.join().unwrap();
}

#[test]
fn test_offloader_panic_default() {
    const FATAL_DESC: &Descriptor = polog::log_descriptor_ref!(Level::Fatal, "Fatal message");

    let tracker = Tracker::default();
    let (handler, service) = new_test_offloader(tracker.clone());
    let worker = service.spawn().unwrap();

    let _unused = catch_unwind_on_thread(|| {
        handler.panic(FATAL_DESC, None);
    })
    .unwrap_err();
    assert_eq!(tracker.take_events(), [""; 0]); // The offloader panicked.

    drop(handler);
    worker.join().unwrap();
}

#[expect(clippy::arithmetic_side_effects, reason = "okay in tests")]
#[test]
fn test_offloader_flush_timeout() {
    let tracker = Tracker::default();
    let (handler, service) = new_offloader(
        tracker.clone(),
        OffloaderCapacity::Unbounded,
        OffloaderBackpressurePolicy::Block,
        Some(Duration::from_millis(1)),
        |_, ev: !| match ev {},
    );
    let logger = Logger::new(handler.clone());
    let worker = service.spawn().unwrap();

    loop {
        polog::info!(&logger, "Message");
        if tracker.take_events().is_empty() {
            // Messages has not bee flushed yet.
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }

    let mut events = vec![];
    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
        events.append(&mut tracker.take_events());
        if ["try_enable", "log_static", "flush_blocking"]
            .into_iter()
            .all(|event| events.contains(&event))
        {
            break;
        }
        assert!(Instant::now() < deadline, "Timed out waiting for events");
        std::thread::sleep(Duration::from_millis(1));
    }

    handler.stop();
    worker.join().unwrap();
}

#[test]
fn test_offloader_shutdown_on_drop() {
    let tracker = Tracker::default();
    let (handler, service) = new_test_offloader(tracker.clone());
    let worker = service.spawn().unwrap();

    drop(handler);
    worker.join().unwrap();
}

#[test]
fn test_offloader_custom_event() {
    enum CustomEvent {
        SetDetailsEnabled(bool),
        AnotherStop,
    }

    let tracker = Tracker::default();
    let (handler, service) = new_offloader(
        tracker.clone(),
        OffloaderCapacity::Unbounded,
        OffloaderBackpressurePolicy::Block,
        Some(Duration::from_millis(1)),
        |tracker, ev: CustomEvent| match ev {
            CustomEvent::SetDetailsEnabled(value) => {
                tracker.set_details_enabled(value);
                ControlFlow::Continue(())
            }
            CustomEvent::AnotherStop => ControlFlow::Break(()),
        },
    );
    let logger = Logger::new_concrete(handler);
    let worker = service.spawn().unwrap();

    polog::info!(&logger, "Message");
    logger.flush_blocking();
    assert_eq!(tracker.take_details(), &[""; 0]);

    logger
        .handler()
        .send_custom(CustomEvent::SetDetailsEnabled(true), None);

    polog::info!(&logger, "Message");
    logger.flush_blocking();
    assert_eq!(
        tracker.take_details(),
        &[
            "try_enable(\"Message\", ())",
            "log_static(\"Message\", (), None, ())"
        ]
    );

    logger.handler().send_custom(CustomEvent::AnotherStop, None);

    worker.join().unwrap();
}

#[test]
fn test_offloader_backpressure() {
    let tracker = Tracker::default();
    tracker.set_details_enabled(true);
    let new_offloader = |policy| {
        new_offloader::<_, (), _, _>(
            tracker.clone(),
            OffloaderCapacity::Bounded(2),
            policy,
            None,
            |_, ev: !| match ev {},
        )
    };

    for (handler, service) in [
        new_offloader(OffloaderBackpressurePolicy::DROP_NEWEST),
        new_offloader(OffloaderBackpressurePolicy::DropNewest {
            timeout: Duration::from_millis(1),
        }),
    ] {
        let logger = Logger::new_concrete(handler);

        polog::info!(&logger, "Event 1");
        polog::info!(&logger, "Event 2");
        polog::info!(&logger, "Event 3");
        polog::info!(&logger, "Event 4");
        let worker = service.spawn().unwrap();
        logger.flush_blocking();

        assert_eq!(
            tracker.take_details(),
            &[
                "try_enable(\"Log events dropped in offloader\", ())",
                "log(\"Log events dropped in offloader\", (), None, ())",
                "try_enable(\"Event 1\", ())",
                "log_static(\"Event 1\", (), None, ())",
                "try_enable(\"Event 2\", ())",
                "log_static(\"Event 2\", (), None, ())",
            ]
        );

        logger.handler().stop();
        worker.join().unwrap();
    }

    for (handler, service) in [
        new_offloader(OffloaderBackpressurePolicy::DROP_OLDEST),
        new_offloader(OffloaderBackpressurePolicy::DropOldest {
            timeout: Duration::from_millis(1),
        }),
    ] {
        let logger = Logger::new_concrete(handler);

        polog::info!(&logger, "Event 1");
        polog::info!(&logger, "Event 2");
        polog::info!(&logger, "Event 3");
        polog::info!(&logger, "Event 4");
        let worker = service.spawn().unwrap();
        logger.flush_blocking();

        assert_eq!(
            tracker.take_details(),
            &[
                "try_enable(\"Log events dropped in offloader\", ())",
                "log(\"Log events dropped in offloader\", (), None, ())",
                "try_enable(\"Event 3\", ())",
                "log_static(\"Event 3\", (), None, ())",
                "try_enable(\"Event 4\", ())",
                "log_static(\"Event 4\", (), None, ())",
            ]
        );

        logger.handler().stop();
        worker.join().unwrap();
    }
}

#[test]
fn test_offloader_handoff_channel() {
    let tracker = Tracker::default();
    let (handler, service) = new_offloader::<_, (), _, _>(
        tracker.clone(),
        OffloaderCapacity::Bounded(0),
        OffloaderBackpressurePolicy::Block,
        None,
        |_, ev: !| match ev {},
    );
    let logger = Logger::new(handler.clone());
    let worker = service.spawn().unwrap();

    polog::info!(&logger, "Message");
    logger.flush_blocking();
    assert_eq!(
        tracker.take_events(),
        &["try_enable", "log_static", "flush_blocking"]
    );

    polog::info!(&logger, "Message");
    logger.flush_blocking();
    assert_eq!(
        tracker.take_events(),
        &["try_enable", "log_static", "flush_blocking"]
    );

    drop(logger);
    worker.join().unwrap();
}

#[test]
fn test_offloader_backpressure_policy_shorthands() {
    assert_eq!(
        OffloaderBackpressurePolicy::DROP_NEWEST,
        OffloaderBackpressurePolicy::DropNewest {
            timeout: Duration::ZERO,
        }
    );
    assert_eq!(
        OffloaderBackpressurePolicy::DROP_OLDEST,
        OffloaderBackpressurePolicy::DropOldest {
            timeout: Duration::ZERO,
        }
    );
}

#[test]
fn test_offloader_drop_service() {
    let tracker = Tracker::default();
    let (handler, service) = new_test_offloader(tracker.clone());
    let logger = Logger::new(handler.clone());
    drop(service);

    polog::info!(&logger, "Message");
    logger.flush_blocking();

    assert_eq!(tracker.take_events(), [""; 0]);
}

#[test]
fn test_offloader_drop_service_into_handler() {
    let tracker = Tracker::default();
    let (handler, service) = new_test_offloader(tracker.clone());
    let logger = Logger::new(handler.clone());
    let _handler = service.drop_into_handler();

    polog::info!(&logger, "Message");
    logger.flush_blocking();

    assert_eq!(tracker.take_events(), [""; 0]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_offloader_flush_on_panic_async_multi_thread() {
    let tracker = Tracker::default();
    let (handler, service) = new_test_offloader(tracker.clone());
    let logger = Logger::new(handler.clone());
    let worker = service.spawn().unwrap();

    logger.flush_on_panic();
    assert_eq!(tracker.take_events(), ["flush_on_panic"]);

    handler.stop();
    worker.join().unwrap();
    assert_eq!(tracker.take_events(), ["flush_blocking"]);

    logger.flush_on_panic();
    assert_eq!(tracker.take_events(), [""; 0]);
}

#[test]
fn test_offloader_external() {
    let tracker = Tracker::default();
    let (handler, service) = new_test_offloader(tracker.clone());
    let logger = Logger::new_concrete(handler.clone());
    let worker = service.spawn().unwrap();

    assert_eq!(logger.handler().max_level_external(), LevelFilter::Trace);
    check_external_handler_fns(logger.handler());
    logger.flush_blocking();

    assert_eq!(
        tracker.take_events(),
        &[
            "is_enabled_external",
            "log_external",
            "is_enabled_external",
            "new_span_external",
            "is_enabled_external",
            "enter_span_external",
            "record_span_external",
            "link_span_external",
            "exit_span_external",
            "close_span_external",
            "flush_blocking"
        ]
    );

    logger.handler().stop();
    worker.join().unwrap();
}

#[test]
fn test_offloader_fmt() {
    let tracker = Tracker::default();
    let (handler, service) = new_test_offloader(tracker.clone());

    assert_eq!(
        format!("{handler:?}"),
        "OffloaderHandle { sender: Sender { .. }, inner: OffloaderInner { receiver: Receiver { .. \
         }, num_events_dropped: 0, is_shutdown: false, span_id_generator: SpanIdGenerator(1), \
         backpressure_policy: Block, flush_interval: None, _context: PhantomData<()> } }",
    );

    assert_eq!(
        format!("{service:?}"),
        "OffloaderService { handler: Tracker(Mutex { data: TrackerInner { span_id_generator: \
         SpanIdGenerator(1), events: [], details: [], details_enabled: false, \
         should_panic_on_bug: None }, poisoned: false, .. }), inner: OffloaderInner { receiver: \
         Receiver { .. }, num_events_dropped: 0, is_shutdown: false, span_id_generator: \
         SpanIdGenerator(1), backpressure_policy: Block, flush_interval: None, _context: \
         PhantomData<()> }, custom_handler: FnMut(..) }",
    );
}
