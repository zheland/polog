use core::fmt::Display;

#[cfg(feature = "alloc")]
use alloc::boxed::Box;
#[cfg(feature = "alloc")]
use alloc::sync::Arc;

use crate::{DynDisplayableMixedArgs, DynMixedArgs, IntoSendable, MixedArgs, private};

pub struct TypeErasedArgs<T>(pub Option<T>);

pub trait DynIntoSendableDisplayable: private::Sealed {
    #[cfg(feature = "alloc")]
    fn take_into_sendable_boxed_displayable(
        &mut self,
    ) -> Option<Box<dyn 'static + Send + Sync + DynDisplayableMixedArgs<'static>>>;

    #[cfg(feature = "alloc")]
    fn take_into_sendable_arc_displayable(
        &mut self,
    ) -> Option<Arc<dyn 'static + Send + Sync + DynDisplayableMixedArgs<'static>>>;
}

impl<'a, T> DynIntoSendableDisplayable for TypeErasedArgs<T>
where
    T: 'a + DynDisplayableMixedArgs<'a> + IntoSendable,
    T::Sendable: DynDisplayableMixedArgs<'static>,
{
    #[cfg(feature = "alloc")]
    #[inline]
    fn take_into_sendable_boxed_displayable(
        &mut self,
    ) -> Option<Box<dyn 'static + Send + Sync + DynDisplayableMixedArgs<'static>>> {
        self.0.take().map(
            |value| -> Box<dyn 'static + Send + Sync + DynDisplayableMixedArgs<'static>> {
                Box::new(value.into_sendable())
            },
        )
    }

    #[cfg(feature = "alloc")]
    #[inline]
    fn take_into_sendable_arc_displayable(
        &mut self,
    ) -> Option<Arc<dyn 'static + Send + Sync + DynDisplayableMixedArgs<'static>>> {
        self.0.take().map(
            |value| -> Arc<dyn 'static + Send + Sync + DynDisplayableMixedArgs<'static>> {
                Arc::new(value.into_sendable())
            },
        )
    }
}

impl<T> private::Sealed for TypeErasedArgs<T> {}

impl<T> MixedArgs for TypeErasedArgs<T>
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

impl<'a, T> DynMixedArgs<dyn 'a + Display> for TypeErasedArgs<T>
where
    T: DynMixedArgs<dyn 'a + Display>,
{
    #[inline]
    fn nth_dyn(&self, index: usize) -> Option<&(dyn 'a + Display)> {
        self.0.as_ref().and_then(|args| T::nth_dyn(args, index))
    }
}

impl<'a, T> DynDisplayableMixedArgs<'a> for TypeErasedArgs<T>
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
