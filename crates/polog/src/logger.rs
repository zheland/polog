#[cfg(feature = "alloc")]
use crate::SpanIdGenerator;
use crate::{Descriptor, DynLogArgs, Level, SpanId};

use core::fmt;

use alloc::sync::Arc;

use crate::Handler;

/// A frontend for emitting events and managing spans.
///
/// `Logger` is the public API through which structured events and spans are
/// produced.
/// It abstracts over the concrete [`Handler`] so that the backend can be
/// swapped or composed without changing call sites.
///
/// # Context
///
/// [`Logger`] is the ergonomic frontend.
/// Every event and span it produces starts from the empty context `()`.
/// Middleware attaches per-invocation metadata by *enriching* that empty
/// context, not by requiring callers to construct one.
///
/// [`Handler`]: crate::Handler
pub struct Logger {
    #[cfg(feature = "alloc")]
    handler: Arc<(SpanIdGenerator, dyn 'static + Send + Sync + Handler<()>)>,
    span: Span,
}

#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
struct Span {
    descriptor: Option<&'static Descriptor>,
    id: Option<SpanId>,
}

impl Logger {
    /// Checks whether the handler accepts the event described by `descriptor`.
    ///
    /// Returns `true` if the event should be processed, or `false` if it should
    /// be silently dropped.
    ///
    /// Callers must invoke this method before constructing log arguments so
    /// that disabled events pay no per‑event cost.
    /// The logging macros perform this two‑step protocol automatically.
    #[inline]
    #[must_use]
    pub fn is_enabled(&self, descriptor: &'static Descriptor) -> bool {
        #[cfg(feature = "alloc")]
        let is_enabled = self.handler.1.is_enabled(descriptor, &());
        #[cfg(not(feature = "alloc"))]
        let is_enabled = false;

        is_enabled
    }

    /// Flushes any buffered records.
    ///
    /// The method may block and is intended for explicit, synchronous flushing.
    #[inline]
    pub fn flush_blocking(&self) {
        #[cfg(feature = "alloc")]
        self.handler.1.flush_blocking();
    }

    /// Flushes any buffered records as part of a failure path.
    ///
    /// Called by [`LoggerExt::flush_and_panic`] and
    /// [`LoggerExt::panic_if_critical`] immediately before
    /// [`BaseHandler::panic`], and by user code from any cooperative failure
    /// context: a panic hook, an `atexit` callback, or a dedicated thread to
    /// which a signal has been routed for handling outside the signal handler.
    #[inline]
    pub fn flush_on_panic(&self) {
        #[cfg(feature = "alloc")]
        self.handler.1.flush_on_panic();
    }

    /// Returns the span ID, if any.
    #[inline]
    #[must_use]
    pub const fn id(&self) -> Option<SpanId> {
        self.span.id
    }

    /// Emits an event with the given structured arguments.
    ///
    /// Callers must first call [`LoggerExt::is_enabled`].
    /// This method does not call [`Handler::is_enabled`] and does not
    /// re-check whether the event is enabled.
    #[inline]
    pub fn log<'b, Args>(&mut self, descriptor: &'static Descriptor, args: &mut Args)
    where
        Args: DynLogArgs<'b>,
    {
        self.handler.1.log(descriptor, args, self.span.id, ());
    }

    /// Opens a new span.
    ///
    /// Callers must first call [`LoggerExt::is_enabled`].
    /// This method does not call [`Handler::is_enabled`] and does not
    /// re-check whether the event is enabled.
    #[inline]
    #[must_use = "if unused, the span will be immediately closed"]
    pub fn span<'b, Args>(&self, descriptor: &'static Descriptor, args: &mut Args) -> Self
    where
        Args: DynLogArgs<'b>,
    {
        #[cfg(feature = "alloc")]
        let span_id = self.handler.0.generate();

        #[cfg(feature = "alloc")]
        (self.handler.1).enter_span(descriptor, args, self.span.id, span_id, ());

        Self {
            #[cfg(feature = "alloc")]
            handler: Arc::clone(&self.handler),
            span: Span {
                descriptor: Some(descriptor),
                id: Some(span_id),
            },
        }
    }

    /// Opens a transparent span that shares the current span ID.
    #[inline]
    #[must_use]
    pub fn transparent_span<'b, Args>(&self) -> Self
    where
        Args: DynLogArgs<'b>,
    {
        Self {
            #[cfg(feature = "alloc")]
            handler: Arc::clone(&self.handler),
            span: Span {
                descriptor: None,
                id: self.span.id,
            },
        }
    }

    /// Logs a critical event and panics unconditionally.
    ///
    /// Flushes buffered records with [`BaseHandler::flush_on_panic`] before
    /// calling [`BaseHandler::panic`].
    ///
    /// # Panics
    ///
    /// Always panics.
    #[inline]
    #[track_caller]
    pub fn flush_and_panic(&mut self, descriptor: &'static Descriptor) -> ! {
        // Ensure buffered fatal logs are written.
        self.handler.1.flush_on_panic();
        self.handler.1.panic(descriptor, self.span.id);
    }

    /// Panics if `descriptor` denotes a critical event.
    ///
    /// A critical event is either [`Level::Fatal`] or [`Level::Bug`] for which
    /// [`BaseHandler::should_panic_on_bug`] returns `true`.
    /// Before panicking, buffered records are flushed with
    /// [`BaseHandler::flush_on_panic`].
    ///
    /// # Panics
    ///
    /// Panics if either condition is fulfilled:
    /// - `descriptor.level == Level::Fatal`.
    /// - `descriptor.level == Level::Bug &&
    ///   logger.should_panic_on_bug(descriptor)`.
    #[inline]
    #[track_caller]
    pub fn panic_if_critical(&mut self, descriptor: &'static Descriptor) {
        if descriptor.level == Level::Fatal
            || (descriptor.level == Level::Bug
                && self.handler.1.should_panic_on_bug(descriptor, self.span.id))
        {
            self.flush_and_panic(descriptor);
        }
    }
}

impl Drop for Logger {
    #[inline]
    fn drop(&mut self) {
        #[cfg(feature = "alloc")]
        if let Some(descriptor) = self.span.descriptor
            && let Some(span_id) = self.span.id
        {
            self.handler.1.exit_span(descriptor, span_id, ());
        }
    }
}

impl fmt::Debug for Logger {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut f = f.debug_struct("Logger");
        #[cfg(feature = "alloc")]
        let &mut _ = f.field("handler", &fmt::from_fn(|f| self.handler.1.debug_fmt(f)));
        let &mut _ = f.field("span", &self.span);
        f.finish()
    }
}
