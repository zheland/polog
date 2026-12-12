use alloc::boxed::Box;
use alloc::sync::Arc;

use crate::{BaseHandler, DynHandler, Logger, SpanId, TypeErasedSharedHandler};

pub struct TypeErasedLogger {
    handler: TypeErasedSharedHandler<()>,
    span_id: Option<SpanId>,
}

impl Logger for TypeErasedLogger {
    type Handler = TypeErasedSharedHandler<()>;

    fn handler_ref(&self) -> &Self::Handler {
        todo!()
    }

    fn handler_mut(&mut self) -> &mut Self::Handler {
        todo!()
    }

    fn span_id(&self) -> Option<SpanId> {
        todo!()
    }

    fn child_borrowing_span_kind(&self) -> crate::SpanKind {
        todo!()
    }
}
