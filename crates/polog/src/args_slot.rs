use core::fmt::Display;

#[cfg(feature = "alloc")]
use alloc::boxed::Box;
#[cfg(feature = "alloc")]
use alloc::sync::Arc;

use crate::{DynDisplayableMixedArgs, DynMixedArgs, IntoSendable, MixedArgs, private};

/// An `Option`-like slot holding a heterogeneous argument tuple.
///
/// The handler either formats the arguments in place (the slot stays
/// populated) or takes them into a sendable, type-erased form via
/// [`DynIntoSendableDisplayable`] (the slot becomes empty).
/// Argument traits forward to the wrapped tuple.
/// An empty slot exposes zero arguments.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default, Debug)]
pub struct ArgsSlot<T>(pub Option<T>);

/// Object-safe conversion of a borrowed argument tuple into a
/// `'static + Send + Sync` form for deferred (off-thread) formatting.
///
/// `'a` is the lifetime of the borrowed input tuple.
/// Each method consumes the tuple via [`IntoSendable`], leaving the receiver
/// empty and returning the erased form.
/// Handlers that format the arguments in place never call these methods.
pub trait DynIntoSendableDisplayable<'a>: private::Sealed {
    /// Takes the tuple into a heap-allocated sendable form.
    ///
    /// Use when the converted tuple will be sent to a single destination, such
    /// as an off-thread worker.
    #[cfg(feature = "alloc")]
    fn take_into_sendable_boxed_displayable(
        &mut self,
    ) -> ArgsSlot<Box<dyn 'static + Send + Sync + DynDisplayableMixedArgs<'static>>>;

    /// Takes the tuple into an `Arc`-shared sendable form.
    ///
    /// Use when the converted tuple must reach multiple destinations, such as
    /// fanout middleware.
    #[cfg(feature = "alloc")]
    fn take_into_sendable_arc_displayable(
        &mut self,
    ) -> ArgsSlot<Arc<dyn 'static + Send + Sync + DynDisplayableMixedArgs<'static>>>;
}

impl<T> MixedArgs for ArgsSlot<T>
where
    T: MixedArgs,
{
    #[inline]
    fn num_args(&self) -> usize {
        self.0.as_ref().map_or(0, T::num_args)
    }

    #[inline]
    fn nth_arg_type_metadata(&self, index: usize) -> Option<crate::TypeMetadata> {
        self.0
            .as_ref()
            .and_then(|args| T::nth_arg_type_metadata(args, index))
    }

    #[inline]
    fn nth_static_arg_type_metadata(&self, index: usize) -> Option<crate::StaticTypeMetadata>
    where
        Self: 'static,
    {
        self.0
            .as_ref()
            .and_then(|args| T::nth_static_arg_type_metadata(args, index))
    }

    #[inline]
    fn nth_arg_as_dyn_any(&self, index: usize) -> Option<&dyn core::any::Any>
    where
        Self: 'static,
    {
        self.0
            .as_ref()
            .and_then(|args| T::nth_arg_as_dyn_any(args, index))
    }
}

impl<'a, T> DynMixedArgs<dyn 'a + Display> for ArgsSlot<T>
where
    T: DynMixedArgs<dyn 'a + Display>,
{
    #[inline]
    fn nth_dyn(&self, index: usize) -> Option<&(dyn 'a + Display)> {
        self.0.as_ref().and_then(|args| T::nth_dyn(args, index))
    }
}

impl<'a, T> DynDisplayableMixedArgs<'a> for ArgsSlot<T>
where
    T: DynDisplayableMixedArgs<'a>,
{
    #[inline]
    fn dyn_display_fmt_nth(
        &self,
        writer: &mut dyn core::fmt::Write,
        index: usize,
    ) -> Option<Result<(), core::fmt::Error>> {
        self.0
            .as_ref()
            .and_then(|args| T::dyn_display_fmt_nth(args, writer, index))
    }
}

impl<'a, T> DynIntoSendableDisplayable<'a> for ArgsSlot<T>
where
    T: 'a + DynDisplayableMixedArgs<'a> + IntoSendable,
    T::Sendable: DynDisplayableMixedArgs<'static>,
{
    #[inline]
    fn take_into_sendable_boxed_displayable(
        &mut self,
    ) -> ArgsSlot<Box<dyn 'static + Send + Sync + DynDisplayableMixedArgs<'static>>> {
        ArgsSlot(self.0.take().map(
            |value| -> Box<dyn 'static + Send + Sync + DynDisplayableMixedArgs<'static>> {
                Box::new(value.into_sendable())
            },
        ))
    }

    #[inline]
    fn take_into_sendable_arc_displayable(
        &mut self,
    ) -> ArgsSlot<Arc<dyn 'static + Send + Sync + DynDisplayableMixedArgs<'static>>> {
        ArgsSlot(self.0.take().map(
            |value| -> Arc<dyn 'static + Send + Sync + DynDisplayableMixedArgs<'static>> {
                Arc::new(value.into_sendable())
            },
        ))
    }
}

impl<T> private::Sealed for ArgsSlot<T> {}
