#[cfg(any(feature = "write", feature = "send"))]
use core::cell::RefCell;
#[cfg(feature = "write")]
use core::fmt;
#[cfg(feature = "write")]
use core::fmt::Write as _;
#[cfg(any(feature = "write", feature = "send"))]
use core::hint::black_box;
#[cfg(all(feature = "write-stderr", feature = "write"))]
use std::io::Write as _;
#[cfg(feature = "write")]
use std::time::SystemTime;

use polog::{BaseHandler, ContextArgs, Descriptor, Handler, LevelFilter, LogArgs, SpanId};
#[cfg(feature = "send")]
use polog::{SharedLogArgs, SharedLogArgsSlot};

thread_local! {
    #[cfg(feature = "write")]
    static BUF: RefCell<String> = RefCell::new(String::with_capacity(512));

    #[cfg(feature = "send")]
    static EVENT: RefCell<Event> = const { RefCell::new(Event::None) };
}

#[derive(Clone, Debug)]
pub struct PologLogger {
    max_level: LevelFilter,
}

#[cfg(feature = "send")]
#[expect(dead_code, reason = "read by the `black_box`")]
enum Event {
    None,
    Log {
        descriptor: &'static Descriptor,
        args: SharedLogArgs,
        span_id: Option<SpanId>,
    },
    EnterSpan {
        descriptor: &'static Descriptor,
        args: SharedLogArgs,
        parent_span_id: Option<SpanId>,
        span_id: SpanId,
    },
    ExitSpan {
        descriptor: &'static Descriptor,
        span_id: SpanId,
    },
}

impl PologLogger {
    #[inline]
    #[must_use]
    pub const fn new(max_level: LevelFilter) -> Self {
        Self { max_level }
    }

    #[cfg(feature = "write")]
    #[inline]
    fn log_write(
        descriptor: &'static Descriptor,
        args: &(dyn '_ + LogArgs<'_>),
        span_id: Option<SpanId>,
    ) {
        BUF.with_borrow_mut(|buf| {
            buf.clear();
            fmt_descriptor(buf, descriptor, "LOG");
            fmt_args(buf, descriptor, args);
            fmt_spans(buf, &[span_id]);
            writeln!(buf).unwrap();

            #[cfg(feature = "write-stderr")]
            let mut stderr = std::io::stderr();
            #[cfg(feature = "write-stderr")]
            stderr.write_all(buf.as_bytes()).unwrap();

            let _ = black_box(buf);
        });
    }

    #[cfg(feature = "write")]
    #[inline]
    fn enter_span_write(
        descriptor: &'static Descriptor,
        args: &(dyn '_ + LogArgs<'_>),
        parent_span_id: Option<SpanId>,
        span_id: SpanId,
    ) {
        BUF.with_borrow_mut(|buf| {
            fmt_descriptor(buf, descriptor, "ENTER");
            fmt_args(buf, descriptor, args);
            fmt_spans(buf, &[parent_span_id, Some(span_id)]);
            writeln!(buf).unwrap();

            #[cfg(feature = "write-stderr")]
            let mut stderr = std::io::stderr();
            #[cfg(feature = "write-stderr")]
            stderr.write_all(buf.as_bytes()).unwrap();

            let _ = black_box(buf);
        });
    }

    #[cfg(feature = "write")]
    #[inline]
    fn exit_span_write(descriptor: &'static Descriptor, span_id: SpanId) {
        BUF.with_borrow_mut(|buf| {
            fmt_descriptor(buf, descriptor, "EXIT");
            fmt_spans(buf, &[Some(span_id)]);
            writeln!(buf).unwrap();

            #[cfg(feature = "write-stderr")]
            let mut stderr = std::io::stderr();
            #[cfg(feature = "write-stderr")]
            stderr.write_all(buf.as_bytes()).unwrap();

            let _ = black_box(buf);
        });
    }
}

impl BaseHandler for PologLogger {
    #[inline]
    fn is_enabled(&self, descriptor: &'static Descriptor) -> bool {
        descriptor.level <= self.max_level
    }

    #[inline]
    fn flush_blocking(&self) {}

    #[inline]
    fn flush_on_panic(&self) {}
}

impl<Context> Handler<Context> for PologLogger
where
    Context: ContextArgs,
{
    #[inline]
    fn log(
        &self,
        descriptor: &'static Descriptor,
        args: &mut (dyn '_ + LogArgs<'_>),
        span_id: Option<SpanId>,
        _context: Context,
    ) {
        #[cfg(feature = "write")]
        Self::log_write(descriptor, &*args, span_id);

        #[cfg(feature = "send")]
        if let SharedLogArgsSlot(Some(args)) = args.take_shared_log_args() {
            EVENT.with_borrow_mut(|event| {
                *event = Event::Log {
                    descriptor,
                    args,
                    span_id,
                };
                let _ = black_box(event);
            });
        }

        #[cfg(not(any(feature = "write", feature = "send")))]
        drop((descriptor, args, span_id));
    }

    #[inline]
    fn enter_span(
        &self,
        descriptor: &'static Descriptor,
        args: &mut (dyn '_ + LogArgs<'_>),
        parent_span_id: Option<SpanId>,
        span_id: SpanId,
        _context: Context,
    ) {
        #[cfg(feature = "write")]
        Self::enter_span_write(descriptor, &*args, parent_span_id, span_id);

        #[cfg(feature = "send")]
        if let SharedLogArgsSlot(Some(args)) = args.take_shared_log_args() {
            EVENT.with_borrow_mut(|event| {
                *event = Event::EnterSpan {
                    descriptor,
                    args,
                    parent_span_id,
                    span_id,
                };
                let _ = black_box(event);
            });
        }

        #[cfg(not(any(feature = "write", feature = "send")))]
        drop((descriptor, args, parent_span_id, span_id));
    }

    #[inline]
    fn exit_span(&self, descriptor: &'static Descriptor, span_id: SpanId, _context: Context) {
        #[cfg(feature = "write")]
        Self::exit_span_write(descriptor, span_id);

        #[cfg(feature = "send")]
        EVENT.with_borrow_mut(|event| {
            *event = Event::ExitSpan {
                descriptor,
                span_id,
            };
            let _ = black_box(event);
        });

        #[cfg(not(any(feature = "write", feature = "send")))]
        let _ = (descriptor, span_id);
    }

    #[inline]
    fn enter_poll_span(
        &self,
        _descriptor: &'static Descriptor,
        _span_id: SpanId,
        _context: Context,
    ) {
    }

    #[inline]
    fn pending_poll_span(
        &self,
        _descriptor: &'static Descriptor,
        _span_id: SpanId,
        _context: Context,
    ) {
    }

    #[inline]
    fn ready_poll_span(
        &self,
        _descriptor: &'static Descriptor,
        _span_id: SpanId,
        _context: Context,
    ) {
    }
}

#[cfg(feature = "write")]
#[inline]
pub fn fmt_descriptor(writer: &mut String, descriptor: &Descriptor, kind: &str) {
    let time = humantime::format_rfc3339_micros(SystemTime::now());
    write!(
        writer,
        "P {time} {} {} {kind} {}",
        descriptor.level.as_uppercase_str(),
        descriptor.module_path,
        descriptor.message,
    )
    .unwrap();
}

#[cfg(feature = "write")]
#[inline]
pub fn fmt_args(writer: &mut String, descriptor: &Descriptor, args: &(dyn '_ + LogArgs<'_>)) {
    let num_args = args.num_args().min(descriptor.param_names.len());
    #[expect(clippy::needless_range_loop, reason = "cleaner code")]
    for i in 0..num_args {
        write!(
            writer,
            " {}={}",
            descriptor.param_names[i],
            fmt::from_fn(|f| args.dyn_display_fmt_nth(f, i).unwrap())
        )
        .unwrap();
    }
}

#[cfg(feature = "write")]
#[inline]
pub fn fmt_spans(writer: &mut String, span_ids: &[Option<SpanId>]) {
    for span_id in span_ids.iter().flatten() {
        write!(writer, " #{}", span_id.0).unwrap();
    }
}
