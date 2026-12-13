use either_1::Either;

use crate::{BaseHandler, ContextArgs, Descriptor, DynLogArgs, Handler, SpanId};

impl<H1, H2> BaseHandler for Either<H1, H2>
where
    H1: BaseHandler,
    H2: BaseHandler,
{
    #[inline]
    fn flush_blocking(&self) {
        match self {
            Self::Left(handler) => H1::flush_blocking(handler),
            Self::Right(handler) => H2::flush_blocking(handler),
        }
    }

    #[inline]
    fn flush_on_panic(&self) {
        match self {
            Self::Left(handler) => H1::flush_on_panic(handler),
            Self::Right(handler) => H2::flush_on_panic(handler),
        }
    }

    #[inline]
    fn should_panic_on_bug(
        &self,
        descriptor: &'static Descriptor,
        span_id: Option<SpanId>,
    ) -> bool {
        match self {
            Self::Left(handler) => H1::should_panic_on_bug(handler, descriptor, span_id),
            Self::Right(handler) => H2::should_panic_on_bug(handler, descriptor, span_id),
        }
    }

    #[inline]
    fn panic(&self, descriptor: &'static Descriptor, span_id: Option<SpanId>) -> ! {
        match self {
            Self::Left(handler) => H1::panic(handler, descriptor, span_id),
            Self::Right(handler) => H2::panic(handler, descriptor, span_id),
        }
    }
}

impl<H1, H2, Context> Handler<Context> for Either<H1, H2>
where
    H1: Handler<Context>,
    H2: Handler<Context>,
    Context: ContextArgs,
{
    #[inline]
    fn is_enabled(&self, descriptor: &'static Descriptor, context: &Context) -> bool {
        match self {
            Self::Left(handler) => H1::is_enabled(handler, descriptor, context),
            Self::Right(handler) => H2::is_enabled(handler, descriptor, context),
        }
    }

    #[inline]
    fn log(
        &self,
        descriptor: &'static Descriptor,
        args: &mut (dyn '_ + DynLogArgs<'_>),
        span_id: Option<SpanId>,
        context: Context,
    ) {
        match self {
            Self::Left(handler) => {
                H1::log(handler, descriptor, args, span_id, context);
            }
            Self::Right(handler) => {
                H2::log(handler, descriptor, args, span_id, context);
            }
        }
    }

    #[inline]
    fn enter_span(
        &self,
        descriptor: &'static Descriptor,
        args: &mut (dyn '_ + DynLogArgs<'_>),
        parent_span_id: Option<SpanId>,
        span_id: SpanId,
        context: Context,
    ) {
        match self {
            Self::Left(handler) => {
                H1::enter_span(handler, descriptor, args, parent_span_id, span_id, context);
            }
            Self::Right(handler) => {
                H2::enter_span(handler, descriptor, args, parent_span_id, span_id, context);
            }
        }
    }

    #[inline]
    fn exit_span(&self, descriptor: &'static Descriptor, span_id: SpanId, context: Context) {
        match self {
            Self::Left(handler) => {
                H1::exit_span(handler, descriptor, span_id, context);
            }
            Self::Right(handler) => {
                H2::exit_span(handler, descriptor, span_id, context);
            }
        }
    }

    #[inline]
    fn enter_poll_span(&self, descriptor: &'static Descriptor, span_id: SpanId, context: Context) {
        match self {
            Self::Left(handler) => {
                H1::enter_poll_span(handler, descriptor, span_id, context);
            }
            Self::Right(handler) => {
                H2::enter_poll_span(handler, descriptor, span_id, context);
            }
        }
    }

    #[inline]
    fn pending_poll_span(
        &self,
        descriptor: &'static Descriptor,
        span_id: SpanId,
        context: Context,
    ) {
        match self {
            Self::Left(handler) => {
                H1::pending_poll_span(handler, descriptor, span_id, context);
            }
            Self::Right(handler) => {
                H2::pending_poll_span(handler, descriptor, span_id, context);
            }
        }
    }

    #[inline]
    fn ready_poll_span(&self, descriptor: &'static Descriptor, span_id: SpanId, context: Context) {
        match self {
            Self::Left(handler) => {
                H1::ready_poll_span(handler, descriptor, span_id, context);
            }
            Self::Right(handler) => {
                H2::ready_poll_span(handler, descriptor, span_id, context);
            }
        }
    }
}
