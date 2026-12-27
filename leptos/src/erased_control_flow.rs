//! `<For>` and `<ShowLet>` with `--cfg erase_components`.
//!
//! Their props don't contain the types of the closures that the builder is given.

use crate::{
    children::ViewFn,
    component::Props,
    into_view::IntoView,
    show_let::{IntoOptionGetter, OptionGetter},
};
use reactive_graph::{
    graph::untrack_with_diagnostics, owner::Owner, prelude::IntoReactiveValue,
    traits::SignalOrFn,
};
use std::{hash::Hash, marker::PhantomData};
use tachys::{
    either::Either,
    reactive_graph::OwnedView,
    view::{
        any_view::{AnyView, IntoMaybeErased},
        keyed::{SerializableKey, keyed},
    },
};

/// The type parameter of a props builder for a required prop that is not set.
#[doc(hidden)]
pub struct Missing;

/// Makes the error for a missing prop name it, like the builders of other components do.
macro_rules! missing_props {
    ($($error:ident $note:literal [$($param:ident),*] $builder:ty;)*) => {
        $(
            #[doc(hidden)]
            #[allow(non_camel_case_types)]
            pub enum $error {}

            impl<$($param),*> $builder {
                #[doc(hidden)]
                #[deprecated(note = $note)]
                pub fn build(self, error: $error) -> ! {
                    match error {}
                }
            }
        )*
    };
}

/// Iterates over children and displays them, keyed by the `key` function given.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "trace", skip_all))]
#[allow(non_snake_case)]
pub fn For<T>(props: ForProps<T>) -> impl IntoView
where
    T: Send + 'static,
{
    untrack_with_diagnostics(move || {
        // the owner of the `For` itself, which outlives the updates of the list, is the parent of
        // the owner of each row
        let parent = Owner::current().expect("no reactive owner");
        crate::__as_shared_reactive_fn(move || (props.rows)(&parent))
    })
}

/// Props for the [`For`] component.
pub struct ForProps<T> {
    rows: Box<dyn Fn(&Owner) -> AnyView + Send>,
    item: PhantomData<fn() -> T>,
}

impl<T> ForProps<T> {
    /// Creates a builder for the props.
    pub fn builder() -> ForPropsBuilder<T> {
        ForPropsBuilder {
            each: Missing,
            key: Missing,
            children: Missing,
            item: PhantomData,
        }
    }
}

impl<T> Props for ForProps<T> {
    type Builder = ForPropsBuilder<T>;

    fn builder() -> Self::Builder {
        Self::builder()
    }
}

#[doc(hidden)]
#[must_use]
pub struct ForPropsBuilder<T, Each = Missing, Key = Missing, Children = Missing>
{
    each: Each,
    key: Key,
    children: Children,
    item: PhantomData<fn() -> T>,
}

impl<T, Each, Key, Children> ForPropsBuilder<T, Each, Key, Children>
where
    T: Send + 'static,
{
    /// Items over which the component should iterate.
    pub fn each<IF, I>(
        self,
        each: IF,
    ) -> ForPropsBuilder<T, (IF,), Key, Children>
    where
        IF: SignalOrFn<Output = I> + Send + 'static,
        I: IntoIterator<Item = T> + Send + 'static,
    {
        ForPropsBuilder {
            each: (each,),
            key: self.key,
            children: self.children,
            item: self.item,
        }
    }

    /// A key function that will be applied to each item.
    pub fn key<KF, K>(
        self,
        key: KF,
    ) -> ForPropsBuilder<T, Each, (KF,), Children>
    where
        KF: Fn(&T) -> K + Send + Clone + 'static,
        K: Eq + Hash + SerializableKey + 'static,
    {
        ForPropsBuilder {
            each: self.each,
            key: (key,),
            children: self.children,
            item: self.item,
        }
    }

    /// A function that takes the item, and returns the view that will be displayed for each item.
    pub fn children<EF, N>(
        self,
        children: EF,
    ) -> ForPropsBuilder<T, Each, Key, (EF,)>
    where
        EF: Fn(T) -> N + Send + Clone + 'static,
        N: IntoView + 'static,
    {
        ForPropsBuilder {
            each: self.each,
            key: self.key,
            children: (children,),
            item: self.item,
        }
    }
}

impl<IF, I, T, EF, N, KF, K> ForPropsBuilder<T, (IF,), (KF,), (EF,)>
where
    IF: SignalOrFn<Output = I> + Send + 'static,
    I: IntoIterator<Item = T> + Send + 'static,
    EF: Fn(T) -> N + Send + Clone + 'static,
    N: IntoView + 'static,
    KF: Fn(&T) -> K + Send + Clone + 'static,
    K: Eq + Hash + SerializableKey + 'static,
    T: Send + 'static,
{
    /// Creates the props.
    pub fn build(self) -> ForProps<T> {
        let (each,) = self.each;
        let (key,) = self.key;
        let (children,) = self.children;
        ForProps {
            rows: Box::new(move |parent| {
                let children = children.clone();
                let parent = parent.clone();
                #[allow(clippy::type_complexity)]
                let view: Box<
                    dyn Fn(usize, T) -> (fn(usize), OwnedView<AnyView>) + Send,
                > = Box::new(move |_, child| {
                    let owner = parent.with(Owner::new);
                    let view =
                        owner.with(|| children(child).into_maybe_erased());
                    (drop as fn(usize), OwnedView::new_with_owner(view, owner))
                });
                keyed(each.run(), key.clone(), view).into_maybe_erased()
            }),
            item: self.item,
        }
    }
}

missing_props! {
    ForPropsBuilder_Error_Missing_required_field_each "Missing required field each"
        [T, Key, Children] ForPropsBuilder<T, Missing, Key, Children>;
    ForPropsBuilder_Error_Missing_required_field_key "Missing required field key"
        [T, Each, Children] ForPropsBuilder<T, (Each,), Missing, Children>;
    ForPropsBuilder_Error_Missing_required_field_children "Missing required field children"
        [T, Each, Key] ForPropsBuilder<T, (Each,), (Key,), Missing>;
}

/// Like `<Show>` but for `Option`.
#[allow(non_snake_case)]
pub fn ShowLet<T>(props: ShowLetProps<T>) -> impl IntoView
where
    T: 'static,
{
    crate::__as_shared_reactive_fn(props.view)
}

/// Props for the [`ShowLet`] component.
pub struct ShowLetProps<T> {
    view: Box<dyn Fn() -> Either<AnyView, AnyView> + Send>,
    value: PhantomData<fn() -> T>,
}

impl<T> ShowLetProps<T> {
    /// Creates a builder for the props.
    pub fn builder() -> ShowLetPropsBuilder<T> {
        ShowLetPropsBuilder {
            children: Missing,
            some: Missing,
            fallback: ViewFn::default(),
            value: PhantomData,
        }
    }
}

impl<T> Props for ShowLetProps<T> {
    type Builder = ShowLetPropsBuilder<T>;

    fn builder() -> Self::Builder {
        Self::builder()
    }
}

#[doc(hidden)]
#[must_use]
pub struct ShowLetPropsBuilder<T, Children = Missing, Value = Missing> {
    children: Children,
    some: Value,
    fallback: ViewFn,
    value: PhantomData<fn() -> T>,
}

impl<T, Children, Value> ShowLetPropsBuilder<T, Children, Value>
where
    T: 'static,
{
    /// The children will be shown whenever `value` is `Some`.
    ///
    /// They take the inner value as an argument. Use `let:` to bind the value to a variable.
    pub fn children<ChFn, V>(
        self,
        children: ChFn,
    ) -> ShowLetPropsBuilder<T, (ChFn,), Value>
    where
        ChFn: Fn(T) -> V + Send + Clone + 'static,
        V: IntoView + 'static,
    {
        ShowLetPropsBuilder {
            children: (children,),
            some: self.some,
            fallback: self.fallback,
            value: self.value,
        }
    }

    /// A signal of type `Option` or a closure that returns an `Option`.
    /// If the value is `Some`, the children will be shown.
    /// Otherwise the fallback will be shown, if present.
    pub fn some<M>(
        self,
        some: impl IntoOptionGetter<T, M>,
    ) -> ShowLetPropsBuilder<T, Children, OptionGetter<T>> {
        ShowLetPropsBuilder {
            children: self.children,
            some: some.into_option_getter(),
            fallback: self.fallback,
            value: self.value,
        }
    }

    /// A closure that returns what gets rendered when the value is `None`.
    /// By default this is the empty view.
    ///
    /// You can think of it as the closure inside `.unwrap_or_else(|| fallback())`.
    pub fn fallback<M>(
        mut self,
        fallback: impl IntoReactiveValue<ViewFn, M>,
    ) -> Self {
        self.fallback = fallback.into_reactive_value();
        self
    }
}

impl<T, ChFn, V> ShowLetPropsBuilder<T, (ChFn,), OptionGetter<T>>
where
    ChFn: Fn(T) -> V + Send + Clone + 'static,
    V: IntoView + 'static,
    T: 'static,
{
    /// Creates the props.
    pub fn build(self) -> ShowLetProps<T> {
        let (children,) = self.children;
        let (some, fallback) = (self.some, self.fallback);
        ShowLetProps {
            view: Box::new(move || match some.run() {
                Some(value) => {
                    Either::Left(children(value).into_maybe_erased())
                }
                None => Either::Right(fallback.run()),
            }),
            value: self.value,
        }
    }
}

missing_props! {
    ShowLetPropsBuilder_Error_Missing_required_field_children "Missing required field children"
        [T, Value] ShowLetPropsBuilder<T, Missing, Value>;
    ShowLetPropsBuilder_Error_Missing_required_field_some "Missing required field some"
        [T, ChFn] ShowLetPropsBuilder<T, (ChFn,), Missing>;
}
