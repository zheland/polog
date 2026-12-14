#![expect(missing_docs, reason = "okay in tests")]
#![allow(unused_crate_dependencies, reason = "okay in tests")]
#![expect(clippy::unwrap_used, reason = "okay in tests")]

use core::sync::atomic::{self, AtomicBool};
use std::sync::Mutex;
use std::vec::Vec;

use polog::{
    ContextArgs, Descriptor, DynLogArgs, Handler, Level, Logger, SpanId, log_descriptor_ref,
};
use polog_test_helpers::panic::catch_unwind_on_thread;

#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
struct Event {
    descriptor: &'static Descriptor,
    span_id: Option<SpanId>,
    formatted_args: Vec<String>,
}

#[derive(Debug)]
struct PanicHandler {
    events: Mutex<Vec<Event>>,
    panic_on_bug: AtomicBool,
}

impl PanicHandler {
    #[inline]
    #[must_use]
    const fn new() -> Self {
        Self {
            events: Mutex::new(Vec::new()),
            panic_on_bug: AtomicBool::new(false),
        }
    }

    #[inline]
    fn log_impl(
        &self,
        descriptor: &'static Descriptor,
        args: &(dyn '_ + DynLogArgs<'_>),
        span_id: Option<SpanId>,
    ) {
        let formatted_args = (0..args.num_args())
            .map(|n| {
                let mut string = String::new();
                args.dyn_display_fmt_nth(&mut string, n).unwrap().unwrap();
                string
            })
            .collect();
        self.events.lock().unwrap().push(Event {
            descriptor,
            span_id,
            formatted_args,
        });
    }
}

impl polog::BaseHandler for PanicHandler {
    #[inline]
    fn flush_blocking(&self) {}

    #[inline]
    fn flush_on_panic(&self) {}

    #[inline]
    fn should_panic_on_bug(
        &self,
        _descriptor: &'static Descriptor,
        _span_id: Option<SpanId>,
    ) -> bool {
        self.panic_on_bug.load(atomic::Ordering::Relaxed)
    }
}

#[expect(clippy::unimplemented, reason = "okay in tests")]
impl<Context> Handler<Context> for PanicHandler
where
    Context: ContextArgs,
{
    #[inline]
    fn is_enabled(&self, _descriptor: &'static Descriptor, _context: &Context) -> bool {
        true
    }

    #[inline]
    fn log(
        &self,
        descriptor: &'static Descriptor,
        args: &mut (dyn '_ + DynLogArgs<'_>),
        span_id: Option<SpanId>,
        _context: Context,
    ) {
        self.log_impl(descriptor, args, span_id);
    }

    #[inline]
    fn enter_span(
        &self,
        _descriptor: &'static Descriptor,
        _args: &mut (dyn '_ + DynLogArgs<'_>),
        _parent_span_id: Option<SpanId>,
        _span_id: SpanId,
        _context: Context,
    ) {
    }

    #[inline]
    fn exit_span(&self, _descriptor: &'static Descriptor, _span_id: SpanId, _context: Context) {}

    #[inline]
    fn enter_poll_span(
        &self,
        _descriptor: &'static Descriptor,
        _span_id: SpanId,
        _context: Context,
    ) {
        unimplemented!()
    }

    #[inline]
    fn pending_poll_span(
        &self,
        _descriptor: &'static Descriptor,
        _span_id: SpanId,
        _context: Context,
    ) {
        unimplemented!()
    }

    #[inline]
    fn ready_poll_span(
        &self,
        _descriptor: &'static Descriptor,
        _span_id: SpanId,
        _context: Context,
    ) {
        unimplemented!()
    }
}

#[test]
fn test_panic_and_bug() {
    let logger = Logger::new_concrete(PanicHandler::new());

    let result = catch_unwind_on_thread(|| {
        polog::fatal!(&logger, "fatal example"; f1 = 1, f2 = 2);
    });
    let err = result.unwrap_err();
    assert!(err.starts_with("FATAL at root span in panic at crates/polog/tests/panic.rs:"));
    assert!(err.ends_with(": fatal example"));

    let result = catch_unwind_on_thread(|| {
        polog::bug!(&logger, "bug example"; b1 = 3, b2 = 4);
    });
    assert_eq!(result, Ok(()));

    let result = catch_unwind_on_thread(|| {
        (logger.handler().panic_on_bug).store(true, atomic::Ordering::Relaxed);
        polog::bug!(&logger, "bug example"; b1 = 3, b2 = 4);
    });
    let err = result.unwrap_err();
    assert!(err.starts_with("BUG   at root span in panic at crates/polog/tests/panic.rs:"));
    assert!(err.ends_with(": bug example"));
}

#[expect(clippy::too_many_lines, reason = "better to keep together")]
#[test]
fn test_panic_and_bug_assert() {
    let logger = Logger::new_concrete(PanicHandler::new());
    let result = catch_unwind_on_thread(|| {
        let logger = polog::info_span!(&logger, "unnamed span");
        polog::bug_assert!(2 - 1 == 1, &logger);
        polog::bug_assert!("abc".len() == 2, &logger);
        polog::fatal_assert!(2 - 1 == 1, &logger);
        polog::fatal_assert!("abc".len() == 2, &logger);
    });
    let err = result.unwrap_err();
    assert!(err.starts_with("FATAL at span 1 in panic at crates/polog/tests/panic.rs:"));
    assert!(err.ends_with(": Assertion `\"abc\".len() == 2` failed"));

    let result = catch_unwind_on_thread(|| {
        let logger = polog::info_span!(&logger, "unnamed span");
        polog::bug_assert!(2 - 1 == 1, &logger, "first assert"; a1 = 1, a2 = 2);
        polog::bug_assert!("abc".len() == 2, &logger, "second assert"; a3 = 3, a4 = 4);
        polog::fatal_assert!(2 - 1 == 1, &logger, "third assert"; a1 = 1, a2 = 2);
        polog::fatal_assert!("abc".len() == 2, &logger, "fourth assert"; a3 = 3, a4 = 4);
    });
    let err = result.unwrap_err();
    assert!(err.starts_with("FATAL at span 2 in panic at crates/polog/tests/panic.rs:"));
    assert!(err.ends_with(": fourth assert"));

    let result = catch_unwind_on_thread(|| {
        let logger = polog::info_span!(&logger, "unnamed span");
        polog::bug_assert!(2 - 1 == 1, &logger, "first assert"; a1 = 1, a2 = 2);
        polog::bug_assert!("abc".len() == 2, &logger, "second assert"; a3 = 3, a4 = 4);
    });
    assert_eq!(result, Ok(()));

    let result = catch_unwind_on_thread(|| {
        (logger.handler().panic_on_bug).store(true, atomic::Ordering::Relaxed);
        let logger = polog::info_span!(&logger, "unnamed span");
        polog::bug_assert!(2 - 1 == 1, &logger, "first assert"; a1 = 1, a2 = 2);
        polog::bug_assert!("abc".len() == 2, &logger, "second assert"; a3 = 3, a4 = 4);
    });
    let err = result.unwrap_err();
    assert!(err.starts_with("BUG   at span 4 in panic at crates/polog/tests/panic.rs:"));
    assert!(err.ends_with(": second assert"));

    assert!(matches!(
        logger.handler().events.lock().unwrap().as_slice(),
        &[
            Event {
                descriptor: Descriptor {
                    module_path: "panic",
                    target: None,
                    message: "Assertion `\"abc\".len() == 2` failed",
                    param_names: [],
                    level: Level::Bug,
                    ..
                },
                span_id: span_id_11,
                ..
            },
            Event {
                descriptor: Descriptor {
                    message: "Assertion `\"abc\".len() == 2` failed",
                    param_names: [],
                    level: Level::Fatal,
                    ..
                },
                span_id: span_id_12,
                ..
            },
            Event {
                descriptor: Descriptor {
                    message: "second assert",
                    param_names: ["a3", "a4"],
                    level: Level::Bug,
                    ..
                },
                span_id: span_id_21,
                ..
            },
            Event {
                descriptor: Descriptor {
                    message: "fourth assert",
                    param_names: ["a3", "a4"],
                    level: Level::Fatal,
                    ..
                },
                span_id: span_id_22,
                ..
            },
            Event {
                descriptor: Descriptor {
                    message: "second assert",
                    param_names: ["a3", "a4"],
                    level: Level::Bug,
                    ..
                },
                span_id: span_id_31,
                ..
            },
            Event {
                descriptor: Descriptor {
                    message: "second assert",
                    param_names: ["a3", "a4"],
                    level: Level::Bug,
                    ..
                },
                span_id: span_id_41,
                ..
            }
        ] if span_id_11.unwrap().0.get() == 1
            && span_id_12.unwrap().0.get() == 1
            && span_id_21.unwrap().0.get() == 2
            && span_id_22.unwrap().0.get() == 2
            && span_id_31.unwrap().0.get() == 3
            && span_id_41.unwrap().0.get() == 4
    ));
}

#[expect(clippy::too_many_lines, reason = "better to keep together")]
#[test]
fn test_panic_and_bug_assert_eq() {
    let logger = Logger::new_concrete(PanicHandler::new());

    let result = catch_unwind_on_thread(|| {
        let logger = polog::info_span!(&logger, "unnamed span");
        polog::bug_assert_eq!(2 - 1, 1, &logger);
        polog::bug_assert_eq!("abc".len(), 2, &logger);
        polog::fatal_assert_eq!(2 - 1, 1, &logger);
        polog::fatal_assert_eq!("abc".len(), 2, &logger);
    });
    let err = result.unwrap_err();
    assert!(err.starts_with("FATAL at span 1 in panic at crates/polog/tests/panic.rs:"));
    assert!(err.ends_with(": Assertion `\"abc\".len() == 2` failed"));

    let result = catch_unwind_on_thread(|| {
        let logger = polog::info_span!(&logger, "unnamed span");
        polog::bug_assert_eq!(2 - 1, 1, &logger, "first assert"; a1 = 1, a2 = 2);
        polog::bug_assert_eq!("abc".len(), 2, &logger, "second assert"; a3 = 3, a4 = 4);
        polog::fatal_assert_eq!(2 - 1, 1, &logger, "third assert"; a1 = 1, a2 = 2);
        polog::fatal_assert_eq!("abc".len(), 2, &logger, "fourth assert"; a3 = 3, a4 = 4);
    });
    let err = result.unwrap_err();
    assert!(err.starts_with("FATAL at span 2 in panic at crates/polog/tests/panic.rs:"));
    assert!(err.ends_with(": fourth assert"));

    let result = catch_unwind_on_thread(|| {
        let logger = polog::info_span!(&logger, "unnamed span");
        polog::bug_assert_eq!(2 - 1, 1, &logger, "first assert"; a1 = 1, a2 = 2);
        polog::bug_assert_eq!("abc".len(), 2, &logger, "second assert"; a3 = 3, a4 = 4);
    });
    assert_eq!(result, Ok(()));

    let result = catch_unwind_on_thread(|| {
        (logger.handler().panic_on_bug).store(true, atomic::Ordering::Relaxed);
        let logger = polog::info_span!(&logger, "unnamed span");
        polog::bug_assert_eq!(2 - 1, 1, &logger, "first assert"; a1 = 1, a2 = 2);
        polog::bug_assert_eq!("abc".len(), 2, &logger, "second assert"; a3 = 3, a4 = 4);
    });
    let err = result.unwrap_err();
    assert!(err.starts_with("BUG   at span 4 in panic at crates/polog/tests/panic.rs:"));
    assert!(err.ends_with(": second assert"));

    assert!(matches!(
        logger.handler().events.lock().unwrap().as_slice(),
        &[
            Event {
                descriptor: Descriptor {
                    module_path: "panic",
                    target: None,
                    message: "Assertion `\"abc\".len() == 2` failed",
                    param_names: ["\"abc\".len()", "2"],
                    level: Level::Bug,
                    ..
                },
                span_id: span_id_11,
                ..
            },
            Event {
                descriptor: Descriptor {
                    message: "Assertion `\"abc\".len() == 2` failed",
                    param_names: ["\"abc\".len()", "2"],
                    level: Level::Fatal,
                    ..
                },
                span_id: span_id_12,
                ..
            },
            Event {
                descriptor: Descriptor {
                    message: "second assert",
                    param_names: ["a3", "a4"],
                    level: Level::Bug,
                    ..
                },
                span_id: span_id_21,
                ..
            },
            Event {
                descriptor: Descriptor {
                    message: "fourth assert",
                    param_names: ["a3", "a4"],
                    level: Level::Fatal,
                    ..
                },
                span_id: span_id_22,
                ..
            },
            Event {
                descriptor: Descriptor {
                    message: "second assert",
                    param_names: ["a3", "a4"],
                    level: Level::Bug,
                    ..
                },
                span_id: span_id_31,
                ..
            },
            Event {
                descriptor: Descriptor {
                    message: "second assert",
                    param_names: ["a3", "a4"],
                    level: Level::Bug,
                    ..
                },
                span_id: span_id_41,
                ..
            }
        ] if span_id_11.unwrap().0.get() == 1
            && span_id_12.unwrap().0.get() == 1
            && span_id_21.unwrap().0.get() == 2
            && span_id_22.unwrap().0.get() == 2
            && span_id_31.unwrap().0.get() == 3
            && span_id_41.unwrap().0.get() == 4
    ));
}

#[expect(clippy::too_many_lines, reason = "better to keep together")]
#[test]
fn test_panic_and_bug_assert_ne() {
    let logger = Logger::new_concrete(PanicHandler::new());

    let result = catch_unwind_on_thread(|| {
        let logger = polog::info_span!(&logger, "unnamed span");
        polog::bug_assert_ne!(3 - 1, 1, &logger);
        polog::bug_assert_ne!("abc".len(), 3, &logger);
        polog::fatal_assert_ne!(3 - 1, 1, &logger);
        polog::fatal_assert_ne!("abc".len(), 3, &logger);
    });
    let err = result.unwrap_err();
    assert!(err.starts_with("FATAL at span 1 in panic at crates/polog/tests/panic.rs:"));
    assert!(err.ends_with(": Assertion `\"abc\".len() != 3` failed"));

    let result = catch_unwind_on_thread(|| {
        let logger = polog::info_span!(&logger, "unnamed span");
        polog::bug_assert_ne!(3 - 1, 1, &logger, "first assert"; a1 = 1, a2 = 2);
        polog::bug_assert_ne!("abc".len(), 3, &logger, "second assert"; a3 = 3, a4 = 4);
        polog::fatal_assert_ne!(3 - 1, 1, &logger, "third assert"; a1 = 1, a2 = 2);
        polog::fatal_assert_ne!("abc".len(), 3, &logger, "fourth assert"; a3 = 3, a4 = 4);
    });
    let err = result.unwrap_err();
    assert!(err.starts_with("FATAL at span 2 in panic at crates/polog/tests/panic.rs:"));
    assert!(err.ends_with(": fourth assert"));

    let result = catch_unwind_on_thread(|| {
        let logger = polog::info_span!(&logger, "unnamed span");
        polog::bug_assert_ne!(3 - 1, 1, &logger, "first assert"; a1 = 1, a2 = 2);
        polog::bug_assert_ne!("abc".len(), 3, &logger, "second assert"; a3 = 3, a4 = 4);
    });
    assert_eq!(result, Ok(()));

    let result = catch_unwind_on_thread(|| {
        (logger.handler().panic_on_bug).store(true, atomic::Ordering::Relaxed);
        let logger = polog::info_span!(&logger, "unnamed span");
        polog::bug_assert_ne!(3 - 1, 1, &logger, "first assert"; a1 = 1, a2 = 2);
        polog::bug_assert_ne!("abc".len(), 3, &logger, "second assert"; a3 = 3, a4 = 4);
    });
    let err = result.unwrap_err();
    assert!(err.starts_with("BUG   at span 4 in panic at crates/polog/tests/panic.rs:"));
    assert!(err.ends_with(": second assert"));

    assert!(matches!(
        logger.handler().events.lock().unwrap().as_slice(),
        &[
            Event {
                descriptor: Descriptor {
                    module_path: "panic",
                    target: None,
                    message: "Assertion `\"abc\".len() != 3` failed",
                    param_names: ["\"abc\".len()", "3"],
                    level: Level::Bug,
                    ..
                },
                span_id: span_id_11,
                ..
            },
            Event {
                descriptor: Descriptor {
                    message: "Assertion `\"abc\".len() != 3` failed",
                    param_names: ["\"abc\".len()", "3"],
                    level: Level::Fatal,
                    ..
                },
                span_id: span_id_12,
                ..
            },
            Event {
                descriptor: Descriptor {
                    message: "second assert",
                    param_names: ["a3", "a4"],
                    level: Level::Bug,
                    ..
                },
                span_id: span_id_21,
                ..
            },
            Event {
                descriptor: Descriptor {
                    message: "fourth assert",
                    param_names: ["a3", "a4"],
                    level: Level::Fatal,
                    ..
                },
                span_id: span_id_22,
                ..
            },
            Event {
                descriptor: Descriptor {
                    message: "second assert",
                    param_names: ["a3", "a4"],
                    level: Level::Bug,
                    ..
                },
                span_id: span_id_31,
                ..
            },
            Event {
                descriptor: Descriptor {
                    message: "second assert",
                    param_names: ["a3", "a4"],
                    level: Level::Bug,
                    ..
                },
                span_id: span_id_41,
                ..
            }
        ] if span_id_11.unwrap().0.get() == 1
            && span_id_12.unwrap().0.get() == 1
            && span_id_21.unwrap().0.get() == 2
            && span_id_22.unwrap().0.get() == 2
            && span_id_31.unwrap().0.get() == 3
            && span_id_41.unwrap().0.get() == 4
    ));
}

#[test]
fn test_panic_levels() {
    const FATAL_DESC: &Descriptor = log_descriptor_ref!(Level::Fatal, "Message");
    const BUG_DESC: &Descriptor = log_descriptor_ref!(Level::Bug, "Message");
    const ERROR_DESC: &Descriptor = log_descriptor_ref!(Level::Error, "Message");
    const WARN_DESC: &Descriptor = log_descriptor_ref!(Level::Warn, "Message");
    const INFO_DESC: &Descriptor = log_descriptor_ref!(Level::Info, "Message");
    const DEBUG_DESC: &Descriptor = log_descriptor_ref!(Level::Debug, "Message");
    const TRACE_DESC: &Descriptor = log_descriptor_ref!(Level::Trace, "Message");

    for (desc, prefix) in [
        (FATAL_DESC, "FATAL at root span in panic at"),
        (BUG_DESC, "BUG   at root span in panic at"),
        (ERROR_DESC, "ERROR at root span in panic at"),
        (WARN_DESC, "WARN  at root span in panic at"),
        (INFO_DESC, "INFO  at root span in panic at"),
        (DEBUG_DESC, "DEBUG at root span in panic at"),
        (TRACE_DESC, "TRACE at root span in panic at"),
    ] {
        let result = catch_unwind_on_thread(|| polog::default_log_related_panic(desc, None));
        assert!(result.err().unwrap().starts_with(prefix));
    }
}
