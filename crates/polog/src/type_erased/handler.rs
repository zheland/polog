use alloc::sync::Arc;

use crate::{
    BaseHandler, ContextArgs, Descriptor, DynHandler, Handler, LogArgs, SharedHandler, SpanId,
    SpanKind, StaticLogArgs, TypeErasedArgs,
};

pub struct TypeErasedSharedHandler<Context>(Arc<dyn 'static + Send + Sync + DynHandler<Context>>);

impl<Context> BaseHandler for TypeErasedSharedHandler<Context> {
    fn generate_span_id(&self) -> SpanId {
        todo!()
    }

    fn flush_blocking(&mut self) {
        todo!()
    }

    fn flush_on_panic(&mut self) {
        todo!()
    }

    fn should_panic_on_bug(
        &self,
        _descriptor: &'static Descriptor,
        _span_id: Option<SpanId>,
    ) -> bool {
        cfg!(debug_assertions)
    }

    fn panic(&mut self, descriptor: &'static Descriptor, span_id: Option<SpanId>) -> ! {
        crate::default_log_related_panic(descriptor, span_id);
    }
}

impl<Context> DynHandler<Context> for TypeErasedSharedHandler<Context>
where
    Context: ContextArgs,
{
    fn is_enabled(&self, descriptor: &'static Descriptor, context: &Context) -> bool {
        todo!()
    }

    fn log_dyn(
        &mut self,
        descriptor: &'static Descriptor,
        args: &mut (dyn '_ + crate::DynLogArgs<'_>),
        span_id: Option<SpanId>,
        context: Context,
    ) {
        todo!()
    }

    fn enter_span_dyn(
        &mut self,
        descriptor: &'static Descriptor,
        args: &mut (dyn '_ + crate::DynLogArgs<'_>),
        parent_span_id: Option<SpanId>,
        span_id: SpanId,
        span_kind: crate::SpanKind,
        context: Context,
    ) {
        todo!()
    }

    fn exit_span(
        &mut self,
        descriptor: &'static Descriptor,
        span_id: SpanId,
        span_kind: crate::SpanKind,
        context: Context,
    ) {
        todo!()
    }

    fn enter_poll_span(
        &mut self,
        descriptor: &'static Descriptor,
        span_id: SpanId,
        context: Context,
    ) {
        todo!()
    }

    fn pending_poll_span(
        &mut self,
        descriptor: &'static Descriptor,
        span_id: SpanId,
        context: Context,
    ) {
        todo!()
    }

    fn ready_poll_span(
        &mut self,
        descriptor: &'static Descriptor,
        span_id: SpanId,
        context: Context,
    ) {
        todo!()
    }
}

impl<Context> Handler<Context> for TypeErasedSharedHandler<Context>
where
    Context: ContextArgs,
{
    type EnrichedContext = Context;

    #[inline]
    fn try_enable(
        &self,
        descriptor: &'static Descriptor,
        context: Context,
    ) -> Option<Self::EnrichedContext> {
        DynHandler::is_enabled(self, descriptor, &context).then_some(context)
    }

    #[inline]
    fn log<'a, Args>(
        &mut self,
        descriptor: &'static Descriptor,
        args: Args,
        span_id: Option<SpanId>,
        context: Self::EnrichedContext,
    ) where
        Args: LogArgs<'a>,
    {
        let mut args = TypeErasedArgs(Some(args));
        DynHandler::log_dyn(self, descriptor, &mut args, span_id, context);
    }

    #[inline]
    fn enter_span<'a, Args>(
        &mut self,
        descriptor: &'static Descriptor,
        args: Args,
        parent_span_id: Option<SpanId>,
        span_id: SpanId,
        span_kind: SpanKind,
        context: Self::EnrichedContext,
    ) where
        Args: LogArgs<'a>,
    {
        let mut args = TypeErasedArgs(Some(args));
        DynHandler::enter_span_dyn(
            self,
            descriptor,
            &mut args,
            parent_span_id,
            span_id,
            span_kind,
            context,
        );
    }

    fn log_static<Args>(
        &mut self,
        descriptor: &'static Descriptor,
        args: Args,
        span_id: Option<SpanId>,
        context: Self::EnrichedContext,
    ) where
        Args: StaticLogArgs,
    {
        todo!()
    }

    fn enter_span_static<Args>(
        &mut self,
        descriptor: &'static Descriptor,
        args: Args,
        parent_span_id: Option<SpanId>,
        span_id: SpanId,
        span_kind: SpanKind,
        context: Self::EnrichedContext,
    ) where
        Args: StaticLogArgs,
    {
        todo!()
    }
}

impl<Context> SharedHandler<Context> for TypeErasedSharedHandler<Context> where Context: ContextArgs {}

impl<Context> Clone for TypeErasedSharedHandler<Context> {
    #[inline]
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
