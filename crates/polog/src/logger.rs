#[cfg(feature = "alloc")]
use alloc::sync::Arc;
use core::fmt;
#[cfg(not(feature = "alloc"))]
use core::marker::PhantomData;

#[cfg(feature = "alloc")]
use crate::SpanIdGenerator;
#[cfg(not(feature = "alloc"))]
use crate::default_log_related_panic;
use crate::{Descriptor, Handler, Level, LogArgs, SpanId};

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
pub struct Logger<
    H: ?Sized + 'static + Send + Sync + Handler<()> = dyn 'static + Send + Sync + Handler<()>,
> {
    #[cfg(feature = "alloc")]
    shared: Arc<Shared<H>>,
    #[cfg(not(feature = "alloc"))]
    _handler: PhantomData<H>,
    span: Span,
}

/// State shared by every clone of a [`Logger`] descended from the same root.
///
/// `SpanIdGenerator` and the handler live in **one** allocation so that a
/// single `Arc` shares both: cloning a `Logger` is one refcount bump, and
/// span IDs stay unique across the whole handler tree.
///
/// The generic parameter exists only to make that allocation *constructible*.
/// The stored handler is `dyn Handler`, which is unsized, so a plain
/// `struct Shared { …, handler: dyn Handler }` could never be built with
/// `Arc::new(Shared { … })` — `Arc::new` requires `Sized`.
/// Writing `Shared<H: ?Sized>` lets the literal produce a sized
/// `Shared<ConcreteH>`, which `Arc::new` accepts and which then unsizes to
/// `Shared<dyn Handler>` through `Arc`'s coercion at the annotated binding in
/// [`Logger::new`].
/// The `?Sized` bound is the whole trick.
#[cfg(feature = "alloc")]
struct Shared<H: ?Sized> {
    span_id_generator: SpanIdGenerator,
    handler: H,
}

#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
struct Span {
    descriptor: Option<&'static Descriptor>,
    id: Option<SpanId>,
}

impl Logger {
    /// Creates a logger that erases the handler's concrete type.
    ///
    /// This is the default constructor.
    /// Most code should use it.
    /// To preserve the handler type (for bridges or diagnostic tooling),
    /// use [`new_concrete`].
    ///
    /// The logger starts with no active span.
    /// Every span descendant created from this logger shares one
    /// `SpanIdGenerator`, so span IDs are unique within the handler tree.
    ///
    /// [`new_concrete`]: Self::new_concrete
    #[cfg(feature = "alloc")]
    #[inline]
    #[must_use]
    pub fn new<H>(handler: H) -> Self
    where
        H: 'static + Send + Sync + Handler<()>,
    {
        // `Shared<H>` here is sized.
        // The coercion to `Shared<dyn Handler>` happens through `Arc`'s
        // unsizing on the annotated `let`.
        let shared: Arc<Shared<dyn 'static + Send + Sync + Handler<()>>> = Arc::new(Shared {
            span_id_generator: SpanIdGenerator::new(),
            handler,
        });

        Self {
            shared,
            span: Span {
                descriptor: None,
                id: None,
            },
        }
    }
}

impl<H: ?Sized + 'static + Send + Sync + Handler<()>> Logger<H> {
    /// Creates a logger that preserves the handler's concrete type `H`.
    ///
    /// Most code should use [`new`] instead — it returns an erased `Logger`
    /// and accepts the handler via a generic parameter.
    /// Use this form when you need to reach the handler via
    /// [`Logger::handler`] or the span-ID generator, e.g. when adapting a
    /// foreign logging facade.
    ///
    /// The logger starts with no active span.
    /// Every span descendant created from this logger shares one
    /// `SpanIdGenerator`, so span IDs are unique within the handler tree.
    ///
    /// [`new`]: Self::new
    /// [`Logger::handler`]: Self::handler
    #[cfg(feature = "alloc")]
    #[inline]
    #[must_use]
    pub fn new_concrete(handler: H) -> Self
    where
        H: Sized,
    {
        let shared: Arc<Shared<H>> = Arc::new(Shared {
            span_id_generator: SpanIdGenerator::new(),
            handler,
        });

        Self {
            shared,
            span: Span {
                descriptor: None,
                id: None,
            },
        }
    }

    /// Converts this logger to the type-erased form.
    ///
    /// The `Arc<Shared<H>>` is reused: the fat pointer's data part points at
    /// the same allocation, and its metadata part is `H`'s `Handler` vtable.
    /// No reallocation happens; only the `Logger` value itself (a stack
    /// struct) is rebuilt.
    #[cfg(feature = "alloc")]
    #[inline]
    #[must_use]
    pub fn into_erased(self) -> Logger
    where
        H: Sized,
    {
        let this = core::mem::ManuallyDrop::new(self);
        // SAFETY: `this` is `ManuallyDrop`, so `Logger::drop` will not run.
        // Both fields are read out exactly once and moved into the returned
        // `Logger`, which becomes their sole owner.
        // No other reference to the original `self` survives this function.
        let shared = unsafe { core::ptr::read(&raw const this.shared) };
        // SAFETY: Same as above.
        let span = unsafe { core::ptr::read(&raw const this.span) };
        Logger {
            shared, // Arc<Shared<H>> → Arc<Shared<dyn Handler>> via field coercion
            span,
        }
    }

    /// Returns a shared reference to the underlying handler.
    #[cfg(feature = "alloc")]
    #[inline]
    #[must_use]
    pub fn handler(&self) -> &H {
        &self.shared.handler
    }

    /// Returns a shared reference to the underlying span id generator.
    #[cfg(feature = "alloc")]
    #[inline]
    #[must_use]
    pub fn span_id_generator(&self) -> &SpanIdGenerator {
        &self.shared.span_id_generator
    }

    /// Returns the span ID, if any.
    #[inline]
    #[must_use]
    pub const fn span_id(&self) -> Option<SpanId> {
        self.span.id
    }

    /// Returns the span descriptor, if any.
    #[inline]
    #[must_use]
    pub const fn span_descriptor(&self) -> Option<&'static Descriptor> {
        self.span.descriptor
    }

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
        let is_enabled = self.shared.handler.is_enabled(descriptor);
        #[cfg(not(feature = "alloc"))]
        let is_enabled = false;
        #[cfg(not(feature = "alloc"))]
        let _ = descriptor;

        is_enabled
    }

    /// Emits an event with the given structured arguments.
    ///
    /// Callers must first call [`Logger::is_enabled`].
    /// This method does not call [`BaseHandler::is_enabled`] and does not
    /// re-check whether the event is enabled.
    ///
    /// [`BaseHandler::is_enabled`]: crate::BaseHandler::is_enabled
    #[inline]
    pub fn log<'b, Args>(&self, descriptor: &'static Descriptor, args: &mut Args)
    where
        Args: LogArgs<'b>,
    {
        #[cfg(feature = "alloc")]
        self.shared.handler.log(descriptor, args, self.span.id, ());
        #[cfg(not(feature = "alloc"))]
        let _ = (descriptor, args);
    }

    /// Opens a new span.
    ///
    /// Callers must first call [`Logger::is_enabled`].
    /// This method does not call [`BaseHandler::is_enabled`] and does not
    /// re-check whether the event is enabled.
    ///
    /// [`BaseHandler::is_enabled`]: crate::BaseHandler::is_enabled
    #[inline]
    #[must_use = "if unused, the span will be immediately closed"]
    pub fn span<'b, Args>(&self, descriptor: &'static Descriptor, args: &mut Args) -> Self
    where
        Args: LogArgs<'b>,
    {
        #[cfg(feature = "alloc")]
        let span_id = self.shared.span_id_generator.generate();

        #[cfg(feature = "alloc")]
        (self.shared.handler).enter_span(descriptor, args, self.span.id, span_id, ());

        #[cfg(not(feature = "alloc"))]
        let _ = (descriptor, args);

        Self {
            #[cfg(feature = "alloc")]
            shared: Arc::clone(&self.shared),
            #[cfg(not(feature = "alloc"))]
            _handler: PhantomData,
            span: Span {
                descriptor: Some(descriptor),
                #[cfg(feature = "alloc")]
                id: Some(span_id),
                #[cfg(not(feature = "alloc"))]
                id: None,
            },
        }
    }

    /// Returns a logger that preserves the current span as the parent of its
    /// events and children, but is not a span itself.
    ///
    /// The returned logger shares the handler and [`SpanId`] with `self`, but
    /// has no span descriptor: it does not emit `enter_span` or `exit_span`
    /// events, and dropping it does nothing.
    /// Events and child spans created from it report `self`'s span as their
    /// parent, so they correlate with the current span in the backend's view.
    ///
    /// Unlike [`span`], this does not create a new span; unlike
    /// [`detached_root`], the current span context is preserved.
    /// Use it to hand a logger to another thread or task, or to wrap a future
    /// for poll instrumentation, without starting a new span.
    ///
    /// [`SpanId`]: crate::SpanId
    /// [`span`]: Self::span
    /// [`detached_root`]: Self::detached_root
    #[inline]
    #[must_use]
    pub fn detached(&self) -> Self {
        Self {
            #[cfg(feature = "alloc")]
            shared: Arc::clone(&self.shared),
            #[cfg(not(feature = "alloc"))]
            _handler: PhantomData,
            span: Span {
                descriptor: None,
                id: self.span.id,
            },
        }
    }

    /// Returns a logger that does not carry the current span.
    ///
    /// The returned logger shares the handler and span-ID generator with `self`
    /// through one `Arc` reference-count bump.
    /// Its span is reset: [`span_id`] and [`span_descriptor`] both return
    /// `None`, and dropping it does not emit an `exit_span`.
    ///
    /// Use this when a task or thread needs a logger but must not inherit the
    /// current span.
    ///
    /// Because the returned logger carries no span, dropping it never emits
    /// `exit_span`, and the original logger's span is unaffected.
    ///
    /// [`span_id`]: Self::span_id
    /// [`span_descriptor`]: Self::span_descriptor
    #[inline]
    #[must_use]
    pub fn detached_root(&self) -> Self {
        Self {
            #[cfg(feature = "alloc")]
            shared: Arc::clone(&self.shared),
            #[cfg(not(feature = "alloc"))]
            _handler: PhantomData,
            span: Span {
                descriptor: None,
                id: None,
            },
        }
    }

    /// Forgets the span, preventing its exit event from being emitted when
    /// dropped.
    ///
    /// `forget` is safe, analogous to [`core::mem::forget`]: it cannot cause
    /// undefined behavior or violate Rust's memory safety guarantees.
    /// But it prevents a cleanup step that would normally happen — here, the
    /// span's exit event — and leaves the affected bookkeeping in place.
    /// A backend that tracks open spans by [`SpanId`] retains the span as
    /// active indefinitely, leaking in long-running processes.
    ///
    /// Use `forget` only when its effect on the backend's view of the span tree
    /// is deliberate.
    #[inline]
    pub const fn forget(&mut self) {
        self.span.descriptor = None;
    }

    /// Flushes any buffered records.
    ///
    /// The method may block and is intended for explicit, synchronous flushing.
    #[inline]
    pub fn flush_blocking(&self) {
        #[cfg(feature = "alloc")]
        self.shared.handler.flush_blocking();
    }

    /// Flushes any buffered records as part of a failure path.
    ///
    /// Called by [`Logger::flush_and_panic`] and
    /// [`Logger::panic_if_critical`] immediately before
    /// [`BaseHandler::panic`], and by user code from any cooperative failure
    /// context: a panic hook, an `atexit` callback, or a dedicated thread to
    /// which a signal has been routed for handling outside the signal handler.
    ///
    /// [`BaseHandler::panic`]: crate::BaseHandler::panic
    #[inline]
    pub fn flush_on_panic(&self) {
        #[cfg(feature = "alloc")]
        self.shared.handler.flush_on_panic();
    }

    /// Flushes buffered records and panics unconditionally.
    ///
    /// Flushes buffered records with [`BaseHandler::flush_on_panic`] before
    /// calling [`BaseHandler::panic`].
    ///
    /// # Panics
    ///
    /// Always panics.
    ///
    /// [`BaseHandler::flush_on_panic`]: crate::BaseHandler::flush_on_panic
    /// [`BaseHandler::panic`]: crate::BaseHandler::panic
    #[inline]
    #[track_caller]
    pub fn flush_and_panic(&self, descriptor: &'static Descriptor) -> ! {
        // Ensure buffered fatal logs are written.
        #[cfg(feature = "alloc")]
        self.shared.handler.flush_on_panic();
        #[cfg(feature = "alloc")]
        self.shared.handler.panic(descriptor, self.span.id);

        #[cfg(not(feature = "alloc"))]
        default_log_related_panic(descriptor, self.span.id)
    }

    /// Panics if `descriptor` denotes a critical event.
    ///
    /// A critical event is either [`Level::Fatal`] or [`Level::Bug`] for which
    /// [`BaseHandler::should_panic_on_bug`] returns `true`.
    /// Before panicking, buffered records are flushed with
    /// [`BaseHandler::flush_on_panic`].
    ///
    /// Without the `alloc` feature no handler is attached, and only
    /// [`Level::Fatal`] is treated as critical.
    ///
    /// # Panics
    ///
    /// Panics if either condition is fulfilled:
    /// - `descriptor.level == Level::Fatal`.
    /// - `descriptor.level == Level::Bug &&
    ///   logger.should_panic_on_bug(descriptor)`.
    ///
    /// [`BaseHandler::should_panic_on_bug`]: crate::BaseHandler::should_panic_on_bug
    /// [`BaseHandler::flush_on_panic`]: crate::BaseHandler::flush_on_panic
    #[inline]
    #[track_caller]
    pub fn panic_if_critical(&self, descriptor: &'static Descriptor) {
        #[cfg(feature = "alloc")]
        if descriptor.level == Level::Fatal
            || (descriptor.level == Level::Bug
                && self
                    .shared
                    .handler
                    .should_panic_on_bug(descriptor, self.span.id))
        {
            self.flush_and_panic(descriptor);
        }

        #[cfg(not(feature = "alloc"))]
        if descriptor.level == Level::Fatal {
            self.flush_and_panic(descriptor);
        }
    }
}

impl<H: ?Sized + 'static + Send + Sync + Handler<()>> Drop for Logger<H> {
    #[inline]
    fn drop(&mut self) {
        #[cfg(feature = "alloc")]
        if let Some(descriptor) = self.span.descriptor
            && let Some(span_id) = self.span.id
        {
            self.shared.handler.exit_span(descriptor, span_id, ());
        }
    }
}

impl<H: ?Sized + 'static + Send + Sync + Handler<()>> fmt::Debug for Logger<H> {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut f = f.debug_struct("Logger");
        #[cfg(feature = "alloc")]
        let &mut _ = f.field("shared", &self.shared);
        let &mut _ = f.field("span", &self.span);
        f.finish()
    }
}

#[cfg(feature = "alloc")]
impl<H: ?Sized + 'static + Send + Sync + Handler<()>> fmt::Debug for Shared<H> {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shared")
            .field("span_id_generator", &self.span_id_generator)
            .field("handler", &fmt::from_fn(|f| self.handler.debug_fmt(f)))
            .finish()
    }
}
