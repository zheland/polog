#![expect(missing_docs, reason = "okay in tests")]
#![allow(unused_crate_dependencies, reason = "okay in tests")]
#![expect(clippy::unimplemented, reason = "okay in tests")]
#![expect(clippy::unwrap_used, reason = "okay in tests")]

use core::mem;
use std::collections::VecDeque;

use parking_lot::Mutex;
use polog::{ContextArgs, DynLogArgs, Logger};
use polog_test_helpers::producers;

#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
enum Event {
    Log {
        info: EventInfo,
        span_id: Option<polog::SpanId>,
    },
    Enter {
        info: EventInfo,
        parent_span_id: Option<polog::SpanId>,
        span_id: polog::SpanId,
    },
    Exit {
        span_id: polog::SpanId,
    },
}

#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
struct EventInfo {
    pub location: (&'static str, u32, u32),
    pub module_path: &'static str,
    pub target: Option<&'static str>,
    pub level: polog::Level,
    pub message: &'static str,
    pub param_names: &'static [&'static str],
    pub formatted_args: Vec<String>,
}

#[derive(Debug)]
struct SameThreadHandler(Mutex<VecDeque<Event>>);

impl SameThreadHandler {
    #[inline]
    #[must_use]
    const fn new() -> Self {
        Self(Mutex::new(VecDeque::new()))
    }
}

impl Default for SameThreadHandler {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl polog::BaseHandler for SameThreadHandler {
    #[inline]
    fn flush_blocking(&self) {}

    #[inline]
    fn flush_on_panic(&self) {}
}

impl<Context> polog::Handler<Context> for SameThreadHandler
where
    Context: ContextArgs,
{
    #[inline]
    fn is_enabled(&self, _descriptor: &'static polog::Descriptor, _context: &Context) -> bool {
        true
    }

    #[inline]
    fn log(
        &self,
        descriptor: &'static polog::Descriptor,
        args: &mut (dyn '_ + DynLogArgs<'_>),
        span_id: Option<polog::SpanId>,
        _context: Context,
    ) {
        let info = convert_args_to_event_into(descriptor, args);
        self.0.lock().push_back(Event::Log { info, span_id });
    }

    #[inline]
    fn enter_span(
        &self,
        descriptor: &'static polog::Descriptor,
        args: &mut (dyn '_ + DynLogArgs<'_>),
        parent_span_id: Option<polog::SpanId>,
        span_id: polog::SpanId,
        _context: Context,
    ) {
        let info = convert_args_to_event_into(descriptor, &*args);
        self.0.lock().push_back(Event::Enter {
            info,
            parent_span_id,
            span_id,
        });
    }

    #[inline]
    fn exit_span(
        &self,
        _descriptor: &'static polog::Descriptor,
        span_id: polog::SpanId,
        _context: Context,
    ) {
        self.0.lock().push_back(Event::Exit { span_id });
    }

    #[inline]
    fn enter_poll_span(
        &self,
        _descriptor: &'static polog::Descriptor,
        _span_id: polog::SpanId,
        _context: Context,
    ) {
        unimplemented!()
    }

    #[inline]
    fn pending_poll_span(
        &self,
        _descriptor: &'static polog::Descriptor,
        _span_id: polog::SpanId,
        _context: Context,
    ) {
        unimplemented!()
    }

    #[inline]
    fn ready_poll_span(
        &self,
        _descriptor: &'static polog::Descriptor,
        _span_id: polog::SpanId,
        _context: Context,
    ) {
        unimplemented!()
    }
}

fn convert_args_to_event_into(
    descriptor: &'static polog::Descriptor,
    args: &(dyn '_ + DynLogArgs<'_>),
) -> EventInfo {
    let polog::Descriptor {
        kind: _,
        location,
        module_path,
        target,
        level,
        message,
        param_names,
    } = descriptor;
    let location = (location.file(), location.line(), location.column());
    let formatted_args = (0..args.num_args())
        .map(|n| {
            let mut string = String::new();
            args.dyn_display_fmt_nth(&mut string, n).unwrap().unwrap();
            string
        })
        .collect();
    EventInfo {
        location,
        module_path,
        target: *target,
        level: *level,
        message,
        param_names,
        formatted_args,
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "better to keep within a single function"
)]
#[test]
fn test_same_thread_log() {
    let logger = Logger::new_concrete(SameThreadHandler::new());
    let file = producers::FILE;
    let base_line = producers::PRODUCE_LOGS_BASE_LINE;
    producers::produce_logs(&logger, polog::Level::Error);
    let events = mem::take(&mut *logger.handler().0.lock());
    let mut events = events.into_iter();

    assert_eq!(
        events.next().unwrap(),
        Event::Log {
            info: EventInfo {
                location: (file, base_line + 1, 5),
                module_path: "polog_test_helpers::producers",
                target: None,
                level: polog::Level::Error,
                message: "Oh no!",
                param_names: &["not", "STATIC_VALUE"],
                formatted_args: vec!["again".to_owned(), "static".to_owned()],
            },
            span_id: None,
        }
    );

    assert_eq!(
        events.next().unwrap(),
        Event::Log {
            info: EventInfo {
                location: (file, base_line + 2, 5),
                module_path: "polog_test_helpers::producers",
                target: None,
                level: polog::Level::Warn,
                message: "Sigh!",
                param_names: &["temp"],
                formatted_args: vec!["l1".to_owned()],
            },
            span_id: None,
        }
    );

    assert_eq!(
        events.next().unwrap(),
        Event::Log {
            info: EventInfo {
                location: (file, base_line + 3, 5),
                module_path: "polog_test_helpers::producers",
                target: None,
                level: polog::Level::Info,
                message: "Ok!",
                param_names: &["number", "STATIC_VALUE"],
                formatted_args: vec!["123".to_owned(), "\"static\"".to_owned()],
            },
            span_id: None,
        }
    );

    assert_eq!(
        events.next().unwrap(),
        Event::Log {
            info: EventInfo {
                location: (file, base_line + 4, 5),
                module_path: "polog_test_helpers::producers",
                target: None,
                level: polog::Level::Debug,
                message: "I see!",
                param_names: &["display", "debug"],
                formatted_args: vec!["123".to_owned(), "[\n    1,\n    2,\n    3,\n]".to_owned()],
            },
            span_id: None,
        }
    );

    assert_eq!(
        events.next().unwrap(),
        Event::Log {
            info: EventInfo {
                location: (file, base_line + 5, 5),
                module_path: "polog_test_helpers::producers",
                target: Some("custom_target"),
                level: polog::Level::Trace,
                message: "Too much!",
                param_names: &[
                    "custom1", "custom2", "number", "complex", "arg5", "arg6", "arg7", "arg8",
                    "arg9", "arg10", "arg11", "arg12", "arg13", "arg14", "arg15", "arg16",
                ],
                formatted_args: vec![
                    "Custom(1, 2, 3, 4, 5, 6)".to_owned(),
                    "Custom(\"l1\", \"l2\", \"l1\", \"l2\", \"l1\", \"l2\")".to_owned(),
                    "123.123".to_owned(),
                    "234-007b-3.45456E2-0567-l1".to_owned(),
                    "55".to_owned(),
                    "66".to_owned(),
                    "77".to_owned(),
                    "88".to_owned(),
                    "99".to_owned(),
                    "1010".to_owned(),
                    "1111".to_owned(),
                    "1212".to_owned(),
                    "1313".to_owned(),
                    "1414".to_owned(),
                    "1515".to_owned(),
                    "1616".to_owned(),
                ],
            },
            span_id: None,
        }
    );

    assert!(matches!(
        events.next().unwrap(),
        Event::Log {
            info: EventInfo {
                level: polog::Level::Error,
                message: "Custom level.",
                param_names: &["arg1"],
                ..
            },
            span_id: None
        }
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Log {
            info: EventInfo {
                level: polog::Level::Error,
                target: Some("custom_target"),
                message: "Custom level.",
                param_names: &["arg1"],
                ..
            },
            span_id: None
        }
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Log {
            info: EventInfo {
                level: polog::Level::Debug,
                target: Some("another_target"),
                message: "Custom description.",
                param_names: &["arg2", "arg3"],
                ..
            },
            span_id: None
        }
    ));

    assert_eq!(events.next(), None);
}

#[expect(
    clippy::too_many_lines,
    reason = "better to keep within a single function"
)]
#[cfg(feature = "alloc")]
#[test]
fn test_same_thread_span() {
    use polog::Logger;

    let logger = Logger::new_concrete(SameThreadHandler::new());

    producers::produce_spanned_logs(&logger);
    let events = mem::take(&mut *logger.handler().0.lock());
    let mut events = events.into_iter();

    assert!(matches!(
        events.next().unwrap(),
        Event::Log {
            info: EventInfo {
                level: polog::Level::Error,
                message: "Some error!",
                ..
            },
            span_id: None
        }
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Enter {
            info: EventInfo {
                level: polog::Level::Info,
                message: "Info span.",
                ..
            },
            parent_span_id: None,
            span_id,
        } if span_id.0.get() == 1
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Log {
            info: EventInfo {
                level: polog::Level::Warn,
                message: "Some warn!",
                ..
            },
            span_id,
        } if span_id.unwrap().0.get() == 1
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Enter {
            info: EventInfo {
                level: polog::Level::Info,
                message: "First detached span.",
                ..
            },
            parent_span_id,
            span_id,
        } if parent_span_id.unwrap().0.get() == 1 && span_id.0.get() == 2
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Enter {
            info: EventInfo {
                level: polog::Level::Info,
                message: "Second detached span.",
                ..
            },
            parent_span_id,
            span_id,
        } if parent_span_id.unwrap().0.get() == 1 && span_id.0.get() == 3
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Enter {
            info: EventInfo {
                level: polog::Level::Debug,
                message: "Second in-thread span.",
                ..
            },
            parent_span_id,
            span_id,
        } if parent_span_id.unwrap().0.get() == 3 && span_id.0.get() == 4
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Log {
            info: EventInfo {
                level: polog::Level::Trace,
                message: "Another trace!",
                ..
            },
            span_id,
        } if span_id.unwrap().0.get() == 4
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Exit {
            span_id,
        } if span_id.0.get() == 4
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Enter {
            info: EventInfo {
                level: polog::Level::Info,
                message: "First in-thread span.",
                ..
            },
            parent_span_id,
            span_id,
        } if parent_span_id.unwrap().0.get() == 2 && span_id.0.get() == 5
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Log {
            info: EventInfo {
                level: polog::Level::Trace,
                message: "Some trace!",
                ..
            },
            span_id,
        } if span_id.unwrap().0.get() == 5
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Exit {
            span_id,
        } if span_id.0.get() == 5
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Exit {
            span_id,
        } if span_id.0.get() == 2
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Exit {
            span_id,
        } if span_id.0.get() == 3
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Enter {
            info: EventInfo {
                level: polog::Level::Info,
                message: "First scoped span.",
                ..
            },
            parent_span_id,
            span_id,
        } if parent_span_id.unwrap().0.get() == 1 && span_id.0.get() == 6
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Enter {
            info: EventInfo {
                level: polog::Level::Debug,
                message: "Third in-thread span.",
                ..
            },
            parent_span_id,
            span_id,
        } if parent_span_id.unwrap().0.get() == 6 && span_id.0.get() == 7
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Log {
            info: EventInfo {
                level: polog::Level::Trace,
                message: "Different trace!",
                ..
            },
            span_id,
        } if span_id.unwrap().0.get() == 7
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Exit {
            span_id,
        } if span_id.0.get() == 7
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Exit {
            span_id,
        } if span_id.0.get() == 6
    ));

    assert!(matches!(
        events.next().unwrap(),
        Event::Exit {
            span_id,
        } if span_id.0.get() == 1
    ));

    assert_eq!(events.next(), None);
}
