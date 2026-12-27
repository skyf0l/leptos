//! Deserialization shared by the argument structs that the `server` macro generates.
//!
//! [`deserialize`] reads the arguments as a tuple. It accepts the same data, and returns the same
//! errors, as `#[derive(Deserialize)]`.

use serde::{
    Deserialize, Deserializer,
    de::{DeserializeSeed, Error, IgnoredAny, MapAccess, SeqAccess, Visitor},
};
use std::{fmt, marker::PhantomData};

/// An argument of a server function.
pub trait Arg<'de> {
    /// The type of the argument.
    type Value: Deserialize<'de>;

    /// The value of an argument that is not in the request, unless it is required.
    fn default() -> Option<Self::Value>;
}

/// An argument without attributes.
pub struct Required<T>(PhantomData<T>);

/// An argument with `#[server(default)]`.
pub struct Defaulted<T>(PhantomData<T>);

impl<'de, T: Deserialize<'de>> Arg<'de> for Required<T> {
    type Value = T;

    fn default() -> Option<T> {
        None
    }
}

impl<'de, T: Deserialize<'de> + Default> Arg<'de> for Defaulted<T> {
    type Value = T;

    fn default() -> Option<T> {
        Some(T::default())
    }
}

/// A tuple of [`Arg`]s.
pub trait Args<'de> {
    /// The tuple of argument values.
    type Values;

    /// Reads the arguments by position.
    fn from_seq<A: SeqAccess<'de>>(
        name: &'static str,
        count: usize,
        seq: A,
    ) -> Result<Self::Values, A::Error>;

    /// Reads the arguments by name.
    fn from_map<A: MapAccess<'de>>(
        fields: &'static [&'static str],
        map: A,
    ) -> Result<Self::Values, A::Error>;
}

/// Deserializes the fields of the struct `name` as a tuple.
pub fn deserialize<'de, T, D>(
    deserializer: D,
    name: &'static str,
    fields: &'static [&'static str],
) -> Result<T::Values, D::Error>
where
    T: Args<'de>,
    D: Deserializer<'de>,
{
    let visitor = ArgsVisitor::<T> {
        name,
        fields,
        args: PhantomData,
    };
    deserializer.deserialize_struct(name, fields, visitor)
}

struct ArgsVisitor<T> {
    name: &'static str,
    fields: &'static [&'static str],
    args: PhantomData<T>,
}

impl<'de, T: Args<'de>> Visitor<'de> for ArgsVisitor<T> {
    type Value = T::Values;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "struct {}", self.name)
    }

    fn visit_seq<A: SeqAccess<'de>>(
        self,
        seq: A,
    ) -> Result<Self::Value, A::Error> {
        T::from_seq(self.name, self.fields.len(), seq)
    }

    fn visit_map<A: MapAccess<'de>>(
        self,
        map: A,
    ) -> Result<Self::Value, A::Error> {
        T::from_map(self.fields, map)
    }
}

/// Reads the name of a field as its position, which is out of range for an unknown name.
struct FieldPosition(&'static [&'static str]);

impl<'de> DeserializeSeed<'de> for FieldPosition {
    type Value = usize;

    fn deserialize<D: Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> Result<usize, D::Error> {
        deserializer.deserialize_identifier(self)
    }
}

impl Visitor<'_> for FieldPosition {
    type Value = usize;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("field identifier")
    }

    fn visit_u64<E: Error>(self, position: u64) -> Result<usize, E> {
        Ok(usize::try_from(position).unwrap_or(usize::MAX))
    }

    fn visit_str<E: Error>(self, name: &str) -> Result<usize, E> {
        self.visit_bytes(name.as_bytes())
    }

    fn visit_bytes<E: Error>(self, name: &[u8]) -> Result<usize, E> {
        let position = self.0.iter().position(|field| field.as_bytes() == name);
        Ok(position.unwrap_or(usize::MAX))
    }
}

fn next_element<'de, T: Arg<'de>, A: SeqAccess<'de>>(
    name: &'static str,
    count: usize,
    position: usize,
    seq: &mut A,
) -> Result<T::Value, A::Error> {
    seq.next_element()?.or_else(T::default).ok_or_else(|| {
        let plural = if count == 1 { "" } else { "s" };
        let expected = format!("struct {name} with {count} element{plural}");
        Error::invalid_length(position, &expected.as_str())
    })
}

fn next_value<'de, T: Deserialize<'de>, A: MapAccess<'de>>(
    value: &mut Option<T>,
    field: &'static str,
    map: &mut A,
) -> Result<(), A::Error> {
    if value.is_some() {
        return Err(Error::duplicate_field(field));
    }
    *value = Some(map.next_value()?);
    Ok(())
}

fn value_or_default<'de, T: Arg<'de>, E: Error>(
    value: Option<T::Value>,
    field: &'static str,
) -> Result<T::Value, E> {
    match value.or_else(T::default) {
        Some(value) => Ok(value),
        None => T::Value::deserialize(MissingField(field, PhantomData)),
    }
}

/// Lets a missing `Option` be `None`, and reports any other type as missing.
struct MissingField<E>(&'static str, PhantomData<E>);

impl<'de, E: Error> Deserializer<'de> for MissingField<E> {
    type Error = E;

    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, E> {
        Err(Error::missing_field(self.0))
    }

    fn deserialize_option<V: Visitor<'de>>(
        self,
        visitor: V,
    ) -> Result<V::Value, E> {
        visitor.visit_none()
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf unit unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
    }
}

macro_rules! impl_args {
    ($($ty:ident $position:tt),*) => {
        #[allow(unused_mut, unused_variables)]
        impl<'de, $($ty: Arg<'de>),*> Args<'de> for ($($ty,)*) {
            type Values = ($($ty::Value,)*);

            fn from_seq<Seq: SeqAccess<'de>>(
                name: &'static str,
                count: usize,
                mut seq: Seq,
            ) -> Result<Self::Values, Seq::Error> {
                Ok(($(next_element::<$ty, _>(name, count, $position, &mut seq)?,)*))
            }

            fn from_map<Map: MapAccess<'de>>(
                fields: &'static [&'static str],
                mut map: Map,
            ) -> Result<Self::Values, Map::Error> {
                let mut values: ($(Option<$ty::Value>,)*) = Default::default();
                while let Some(position) =
                    map.next_key_seed(FieldPosition(fields))?
                {
                    match position {
                        $($position => next_value(
                            &mut values.$position,
                            fields[$position],
                            &mut map,
                        )?,)*
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(($(value_or_default::<$ty, _>(
                    values.$position,
                    fields[$position],
                )?,)*))
            }
        }
    };
}

// `server_fn_macro` derives `Deserialize` for a function with more arguments than this.
impl_args!();
impl_args!(A 0);
impl_args!(A 0, B 1);
impl_args!(A 0, B 1, C 2);
impl_args!(A 0, B 1, C 2, D 3);
impl_args!(A 0, B 1, C 2, D 3, E 4);
impl_args!(A 0, B 1, C 2, D 3, E 4, F 5);
impl_args!(A 0, B 1, C 2, D 3, E 4, F 5, G 6);
impl_args!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7);
impl_args!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8);
impl_args!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9);
impl_args!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10);
impl_args!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10, L 11);
