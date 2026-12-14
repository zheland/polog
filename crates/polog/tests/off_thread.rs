#![expect(missing_docs, reason = "okay in tests")]
#![allow(unused_crate_dependencies, reason = "okay in tests")]
#![expect(clippy::unwrap_used, reason = "okay in tests")]

use polog::{
    Args, ContextArgs, DynDisplayableArgs, DynLogArgs, Handler, Logger, PollInstrument,
    SharedDisplayableArgsSlot,
};
use polog_test_helpers::producers;

enum RawEvent {
    Log {
        info: RawEventInfo,
        span_id: Option<polog::SpanId>,
    },
    Enter {
        info: RawEventInfo,
        parent_span_id: Option<polog::SpanId>,
        span_id: polog::SpanId,
    },
    Exit {
        span_id: polog::SpanId,
    },
    EnterPoll {
        span_id: polog::SpanId,
    },
    PendingPoll {
        span_id: polog::SpanId,
    },
    ReadyPoll {
        span_id: polog::SpanId,
    },
}

struct RawEventInfo {
    pub descriptor: &'static polog::Descriptor,
    pub args: SharedDisplayableArgsSlot,
}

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
    EnterPoll {
        span_id: polog::SpanId,
    },
    PendingPoll {
        span_id: polog::SpanId,
    },
    ReadyPoll {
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

impl From<RawEventInfo> for EventInfo {
    fn from(RawEventInfo { descriptor, args }: RawEventInfo) -> Self {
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
        Self {
            location,
            module_path,
            target: *target,
            level: *level,
            message,
            param_names,
            formatted_args,
        }
    }
}

impl From<RawEvent> for Event {
    #[inline]
    fn from(data: RawEvent) -> Self {
        match data {
            RawEvent::Log { info, span_id } => Self::Log {
                info: info.into(),
                span_id,
            },
            RawEvent::Enter {
                info,
                parent_span_id,
                span_id,
            } => Self::Enter {
                info: info.into(),
                parent_span_id,
                span_id,
            },
            RawEvent::Exit { span_id } => Self::Exit { span_id },
            RawEvent::EnterPoll { span_id } => Self::EnterPoll { span_id },
            RawEvent::PendingPoll { span_id } => Self::PendingPoll { span_id },
            RawEvent::ReadyPoll { span_id } => Self::ReadyPoll { span_id },
        }
    }
}

#[derive(Clone, Debug)]
struct OffThreadHandler(tokio::sync::mpsc::UnboundedSender<RawEvent>);

impl OffThreadHandler {
    #[inline]
    #[must_use]
    const fn new(tx: tokio::sync::mpsc::UnboundedSender<RawEvent>) -> Self {
        Self(tx)
    }
}

impl polog::BaseHandler for OffThreadHandler {
    #[inline]
    fn flush_blocking(&self) {}

    #[inline]
    fn flush_on_panic(&self) {}
}

impl<Context> Handler<Context> for OffThreadHandler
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
        self.0
            .send(RawEvent::Log {
                info: RawEventInfo {
                    descriptor,
                    args: args.take_shared_displayable_args(),
                },
                span_id,
            })
            .unwrap();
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
        self.0
            .send(RawEvent::Enter {
                info: RawEventInfo {
                    descriptor,
                    args: args.take_shared_displayable_args(),
                },
                parent_span_id,
                span_id,
            })
            .unwrap();
    }

    #[inline]
    fn exit_span(
        &self,
        _descriptor: &'static polog::Descriptor,
        span_id: polog::SpanId,
        _context: Context,
    ) {
        self.0.send(RawEvent::Exit { span_id }).unwrap();
    }

    #[inline]
    fn enter_poll_span(
        &self,
        _descriptor: &'static polog::Descriptor,
        span_id: polog::SpanId,
        _context: Context,
    ) {
        self.0.send(RawEvent::EnterPoll { span_id }).unwrap();
    }

    #[inline]
    fn pending_poll_span(
        &self,
        _descriptor: &'static polog::Descriptor,
        span_id: polog::SpanId,
        _context: Context,
    ) {
        self.0.send(RawEvent::PendingPoll { span_id }).unwrap();
    }

    #[inline]
    fn ready_poll_span(
        &self,
        _descriptor: &'static polog::Descriptor,
        span_id: polog::SpanId,
        _context: Context,
    ) {
        self.0.send(RawEvent::ReadyPoll { span_id }).unwrap();
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "better to keep within a single function"
)]
#[test]
fn test_async_logger_log() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let logger = Logger::new_concrete(OffThreadHandler::new(tx));
    let file = producers::FILE;
    let base_line = producers::PRODUCE_LOGS_BASE_LINE;
    let handle = std::thread::spawn(move || {
        producers::produce_logs(&logger, polog::Level::Error);
    });

    assert_eq!(
        Event::from(rx.blocking_recv().unwrap()),
        Event::Log {
            info: EventInfo {
                location: (file, base_line + 1, 5),
                module_path: "polog_test_helpers::producers",
                target: None,
                level: polog::Level::Error,
                message: "Oh no!",
                param_names: &["not", "STATIC_VALUE"],
                formatted_args: vec!["again".to_owned(), "static".to_owned()]
            },
            span_id: None
        }
    );

    assert_eq!(
        Event::from(rx.blocking_recv().unwrap()),
        Event::Log {
            info: EventInfo {
                location: (file, base_line + 2, 5),
                module_path: "polog_test_helpers::producers",
                target: None,
                level: polog::Level::Warn,
                message: "Sigh!",
                param_names: &["temp"],
                formatted_args: vec!["l1".to_owned()]
            },
            span_id: None
        }
    );

    assert_eq!(
        Event::from(rx.blocking_recv().unwrap()),
        Event::Log {
            info: EventInfo {
                location: (file, base_line + 3, 5),
                module_path: "polog_test_helpers::producers",
                target: None,
                level: polog::Level::Info,
                message: "Ok!",
                param_names: &["number", "STATIC_VALUE"],
                formatted_args: vec!["123".to_owned(), "\"static\"".to_owned()]
            },
            span_id: None
        }
    );

    assert_eq!(
        Event::from(rx.blocking_recv().unwrap()),
        Event::Log {
            info: EventInfo {
                location: (file, base_line + 4, 5),
                module_path: "polog_test_helpers::producers",
                target: None,
                level: polog::Level::Debug,
                message: "I see!",
                param_names: &["display", "debug"],
                formatted_args: vec!["123".to_owned(), "[\n    1,\n    2,\n    3,\n]".to_owned()]
            },
            span_id: None
        }
    );

    assert_eq!(
        Event::from(rx.blocking_recv().unwrap()),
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
            span_id: None
        }
    );

    assert!(matches!(
        Event::from(rx.blocking_recv().unwrap()),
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
        Event::from(rx.blocking_recv().unwrap()),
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
        Event::from(rx.blocking_recv().unwrap()),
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

    handle.join().unwrap();
    assert!(rx.blocking_recv().is_none());
}

#[expect(
    clippy::too_many_lines,
    reason = "better to keep within a single function"
)]
#[cfg(feature = "alloc")]
#[test]
fn test_async_logger_span() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let logger = Logger::new_concrete(OffThreadHandler::new(tx));
    let handle = std::thread::spawn(move || producers::produce_spanned_logs(&logger));

    assert!(matches!(
        Event::from(rx.blocking_recv().unwrap()),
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
        Event::from(rx.blocking_recv().unwrap()),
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
        Event::from(rx.blocking_recv().unwrap()),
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
        Event::from(rx.blocking_recv().unwrap()),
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
        Event::from(rx.blocking_recv().unwrap()),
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
        Event::from(rx.blocking_recv().unwrap()),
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
        Event::from(rx.blocking_recv().unwrap()),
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
        Event::from(rx.blocking_recv().unwrap()),
        Event::Exit {
            span_id,
        } if span_id.0.get() == 4
    ));

    assert!(matches!(
        Event::from(rx.blocking_recv().unwrap()),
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
        Event::from(rx.blocking_recv().unwrap()),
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
        Event::from(rx.blocking_recv().unwrap()),
        Event::Exit {
            span_id,
        } if span_id.0.get() == 5
    ));

    assert!(matches!(
        Event::from(rx.blocking_recv().unwrap()),
        Event::Exit {
            span_id,
        } if span_id.0.get() == 2
    ));

    assert!(matches!(
        Event::from(rx.blocking_recv().unwrap()),
        Event::Exit {
            span_id,
        } if span_id.0.get() == 3
    ));

    assert!(matches!(
        Event::from(rx.blocking_recv().unwrap()),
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
        Event::from(rx.blocking_recv().unwrap()),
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
        Event::from(rx.blocking_recv().unwrap()),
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
        Event::from(rx.blocking_recv().unwrap()),
        Event::Exit {
            span_id,
        } if span_id.0.get() == 7
    ));

    assert!(matches!(
        Event::from(rx.blocking_recv().unwrap()),
        Event::Exit {
            span_id,
        } if span_id.0.get() == 6
    ));

    assert!(matches!(
        Event::from(rx.blocking_recv().unwrap()),
        Event::Exit {
            span_id,
        } if span_id.0.get() == 1
    ));

    handle.join().unwrap();
    assert!(rx.blocking_recv().is_none());
}

#[expect(
    clippy::too_many_lines,
    reason = "better to keep within a single function"
)]
#[tokio::test]
async fn test_async_logger_async() {
    async fn func1<H>(mut logger: Logger<H>)
    where
        H: ?Sized + 'static + Send + Sync + Handler<()>,
    {
        let mut logger = polog::info_span!(&mut logger, "Fn func1."; qwe = "asd");
        polog::error!(&mut logger, "Some error!"; 2 * 3);
        let deferred = polog::info_span!(&mut logger, "Polled");
        let task1 = tokio::task::spawn(func2.poll_instrument(deferred));
        task1.await.unwrap();
        polog::info!(&mut logger, "Some info!"; 2 * 3);
    }

    async fn func2<H>(mut logger: Logger<H>)
    where
        H: ?Sized + 'static + Send + Sync + Handler<()>,
    {
        polog::warn!(&mut logger, "Some warn!"; 3 * 4);
        tokio::task::yield_now().await;
        polog::warn!(&mut logger, "Another warn!"; 4 * 5);
    }

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let logger = Logger::new_concrete(OffThreadHandler::new(tx));
    let _handle = tokio::task::spawn(func1(logger));

    assert!(matches!(
        Event::from(rx.recv().await.unwrap()),
        Event::Enter {
            info: EventInfo {
                level: polog::Level::Info,
                message: "Fn func1.",
                ..
            },
            parent_span_id,
            span_id,
        } if parent_span_id.is_none() && span_id.0.get() == 1
    ));

    assert!(matches!(
        Event::from(rx.recv().await.unwrap()),
        Event::Log {
            info: EventInfo {
                level: polog::Level::Error,
                message: "Some error!",
                ..
            },
            span_id,
        } if span_id.unwrap().0.get() == 1
    ));

    assert!(matches!(
        Event::from(rx.recv().await.unwrap()),
        Event::Enter {
            info: EventInfo {
                level: polog::Level::Info,
                message: "Polled",
                ..
            },
            parent_span_id,
            span_id,
        } if parent_span_id.unwrap().0.get() == 1 && span_id.0.get() == 2
    ));

    assert!(matches!(
        Event::from(rx.recv().await.unwrap()),
        Event::EnterPoll {
            span_id,
        } if span_id.0.get() == 2
    ));

    assert!(matches!(
        Event::from(rx.recv().await.unwrap()),
        Event::Log {
            info: EventInfo {
                level: polog::Level::Warn,
                message: "Some warn!",
                ..
            },
            span_id,
        } if span_id.unwrap().0.get() == 2
    ));

    assert!(matches!(
        Event::from(rx.recv().await.unwrap()),
        Event::PendingPoll {
            span_id,
        } if span_id.0.get() == 2
    ));

    assert!(matches!(
        Event::from(rx.recv().await.unwrap()),
        Event::EnterPoll {
            span_id,
        } if span_id.0.get() == 2
    ));

    assert!(matches!(
        Event::from(rx.recv().await.unwrap()),
        Event::Log {
            info: EventInfo {
                level: polog::Level::Warn,
                message: "Another warn!",
                ..
            },
            span_id,
        } if span_id.unwrap().0.get() == 2
    ));

    assert!(matches!(
        Event::from(rx.recv().await.unwrap()),
        Event::ReadyPoll {
            span_id,
        } if span_id.0.get() == 2
    ));

    assert!(matches!(
        Event::from(rx.recv().await.unwrap()),
        Event::Exit {
            span_id,
        } if span_id.0.get() == 2
    ));

    assert!(matches!(
        Event::from(rx.recv().await.unwrap()),
        Event::Log {
            info: EventInfo {
                level: polog::Level::Info,
                message: "Some info!",
                ..
            },
            span_id,
        } if span_id.unwrap().0.get() == 1
    ));

    assert!(matches!(
        Event::from(rx.recv().await.unwrap()),
        Event::Exit {
            span_id,
        } if span_id.0.get() == 1
    ));

    assert!(rx.recv().await.is_none());
}
