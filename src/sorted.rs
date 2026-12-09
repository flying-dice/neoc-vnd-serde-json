//! A `serde` serializer that writes compact JSON with every object's keys sorted, straight into a buffer.
//!
//! `serde_json` writes a map in the order it is given, and a Lua table is walked in whatever order its hash holds. The
//! linked module wrote keys sorted (it went through a `serde_json::Value`, whose maps are sorted), so this does the same
//! without the tree: each object's entries are collected in a buffer of the object's own, then written in key order.
//! Everything else (numbers, text, escapes, `null`) is `serde_json`'s own writing, so the output is what
//! `serde_json::to_string` gives for the same value with its objects sorted. A table is only ever a sequence, a map, or
//! a scalar, so what no table is (a tuple, a struct, an enum) is refused.

use serde::ser::{Error as _, Impossible, Serialize, SerializeMap, SerializeSeq, Serializer};

/// Compact JSON of `value`, its objects' keys sorted, appended to `out`.
pub fn write<T: Serialize + ?Sized>(value: &T, out: &mut Vec<u8>) -> Result<(), sj::Error> {
    value.serialize(Sorted(out))
}

/// What a table is not, and so is refused.
fn refused() -> sj::Error {
    sj::Error::custom("only sequences, maps and scalars can be written")
}

/// The serializer: scalars are `serde_json`'s, a sequence or map is written by [`Seq`] and [`Map`].
struct Sorted<'a>(&'a mut Vec<u8>);

impl<'a> Sorted<'a> {
    /// `serde_json`'s own compact writer, for what needs no ordering.
    fn plain(self) -> sj::Serializer<&'a mut Vec<u8>> {
        sj::Serializer::new(self.0)
    }
}

/// `serialize_*` methods that `serde_json` writes as they are.
macro_rules! plain {
    ($($method:ident($($arg:ident: $ty:ty),*);)*) => {
        $(fn $method(self, $($arg: $ty),*) -> Result<(), sj::Error> {
            self.plain().$method($($arg),*)
        })*
    };
}

/// `serialize_*` methods a table never calls.
macro_rules! refuse {
    ($($method:ident($($ty:ty),*) -> $out:ty;)*) => {
        $(fn $method(self, $(_: $ty),*) -> Result<$out, sj::Error> {
            Err(refused())
        })*
    };
}

impl<'a> Serializer for Sorted<'a> {
    type Ok = ();
    type Error = sj::Error;
    type SerializeSeq = Seq<'a>;
    type SerializeMap = Map<'a>;
    type SerializeTuple = Impossible<(), sj::Error>;
    type SerializeTupleStruct = Impossible<(), sj::Error>;
    type SerializeTupleVariant = Impossible<(), sj::Error>;
    type SerializeStruct = Impossible<(), sj::Error>;
    type SerializeStructVariant = Impossible<(), sj::Error>;

    plain! {
        serialize_bool(v: bool);
        serialize_i8(v: i8);
        serialize_i16(v: i16);
        serialize_i32(v: i32);
        serialize_i64(v: i64);
        serialize_u8(v: u8);
        serialize_u16(v: u16);
        serialize_u32(v: u32);
        serialize_u64(v: u64);
        serialize_f32(v: f32);
        serialize_f64(v: f64);
        serialize_char(v: char);
        serialize_str(v: &str);
        serialize_bytes(v: &[u8]);
        serialize_none();
        serialize_unit();
        serialize_unit_struct(name: &'static str);
        serialize_unit_variant(name: &'static str, index: u32, variant: &'static str);
    }

    refuse! {
        serialize_tuple(usize) -> Self::SerializeTuple;
        serialize_tuple_struct(&'static str, usize) -> Self::SerializeTupleStruct;
        serialize_tuple_variant(&'static str, u32, &'static str, usize) -> Self::SerializeTupleVariant;
        serialize_struct(&'static str, usize) -> Self::SerializeStruct;
        serialize_struct_variant(&'static str, u32, &'static str, usize) -> Self::SerializeStructVariant;
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<(), sj::Error> {
        value.serialize(self)
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<(), sj::Error> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: &T,
    ) -> Result<(), sj::Error> {
        Err(refused())
    }

    fn serialize_seq(self, _: Option<usize>) -> Result<Seq<'a>, sj::Error> {
        self.0.push(b'[');
        Ok(Seq {
            out: self.0,
            first: true,
        })
    }

    fn serialize_map(self, _: Option<usize>) -> Result<Map<'a>, sj::Error> {
        Ok(Map {
            out: self.0,
            bytes: Vec::new(),
            entries: Vec::new(),
            key: 0,
        })
    }
}

/// A sequence being written: its elements in order.
struct Seq<'a> {
    out: &'a mut Vec<u8>,
    first: bool,
}

impl SerializeSeq for Seq<'_> {
    type Ok = ();
    type Error = sj::Error;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, element: &T) -> Result<(), sj::Error> {
        if !std::mem::take(&mut self.first) {
            self.out.push(b',');
        }
        element.serialize(Sorted(self.out))
    }

    fn end(self) -> Result<(), sj::Error> {
        self.out.push(b']');
        Ok(())
    }
}

/// A map being written: each entry's key and value go one after the other into `bytes`, `entries` says where each
/// ends, and `end` writes them in key order.
struct Map<'a> {
    out: &'a mut Vec<u8>,
    bytes: Vec<u8>,
    /// Where each entry's key and its value end in `bytes`: `(key_end, value_end)`; an entry starts where the one before
    /// it ended.
    entries: Vec<(usize, usize)>,
    /// Where the key being written ends, between `serialize_key` and `serialize_value`.
    key: usize,
}

impl SerializeMap for Map<'_> {
    type Ok = ();
    type Error = sj::Error;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), sj::Error> {
        key.serialize(Key(&mut self.bytes))?;
        self.key = self.bytes.len();
        Ok(())
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), sj::Error> {
        value.serialize(Sorted(&mut self.bytes))?;
        self.entries.push((self.key, self.bytes.len()));
        Ok(())
    }

    fn end(self) -> Result<(), sj::Error> {
        let Map {
            out,
            bytes,
            mut entries,
            ..
        } = self;
        // each entry's span, so sorting moves 4 words and not the bytes; the stable sort keeps a repeated key's last
        // entry last
        let mut spans = Vec::with_capacity(entries.len());
        let mut start = 0;
        for (key_end, end) in entries.drain(..) {
            spans.push((start, key_end, end));
            start = end;
        }
        spans.sort_by(|a, b| bytes[a.0..a.1].cmp(&bytes[b.0..b.1]));
        out.push(b'{');
        let mut first = true;
        for (index, &(start, key_end, end)) in spans.iter().enumerate() {
            // a key written twice (`{ [1] = "a", ["1"] = "b" }`) is one entry, the last, as in a `serde_json` map
            if spans
                .get(index + 1)
                .is_some_and(|next| bytes[next.0..next.1] == bytes[start..key_end])
            {
                continue;
            }
            if !std::mem::take(&mut first) {
                out.push(b',');
            }
            let key = std::str::from_utf8(&bytes[start..key_end]).map_err(sj::Error::custom)?;
            sj::Serializer::new(&mut *out).serialize_str(key)?;
            out.push(b':');
            out.extend_from_slice(&bytes[key_end..end]);
        }
        out.push(b'}');
        Ok(())
    }
}

/// A map's key, which a table gives as text: its bytes, unescaped, so entries sort as the strings they are.
struct Key<'a>(&'a mut Vec<u8>);

impl Serializer for Key<'_> {
    type Ok = ();
    type Error = sj::Error;
    type SerializeSeq = Impossible<(), sj::Error>;
    type SerializeTuple = Impossible<(), sj::Error>;
    type SerializeTupleStruct = Impossible<(), sj::Error>;
    type SerializeTupleVariant = Impossible<(), sj::Error>;
    type SerializeMap = Impossible<(), sj::Error>;
    type SerializeStruct = Impossible<(), sj::Error>;
    type SerializeStructVariant = Impossible<(), sj::Error>;

    fn serialize_str(self, key: &str) -> Result<(), sj::Error> {
        self.0.extend_from_slice(key.as_bytes());
        Ok(())
    }

    refuse! {
        serialize_bool(bool) -> ();
        serialize_i8(i8) -> ();
        serialize_i16(i16) -> ();
        serialize_i32(i32) -> ();
        serialize_i64(i64) -> ();
        serialize_u8(u8) -> ();
        serialize_u16(u16) -> ();
        serialize_u32(u32) -> ();
        serialize_u64(u64) -> ();
        serialize_f32(f32) -> ();
        serialize_f64(f64) -> ();
        serialize_char(char) -> ();
        serialize_bytes(&[u8]) -> ();
        serialize_none() -> ();
        serialize_unit() -> ();
        serialize_unit_struct(&'static str) -> ();
        serialize_unit_variant(&'static str, u32, &'static str) -> ();
        serialize_seq(Option<usize>) -> Self::SerializeSeq;
        serialize_tuple(usize) -> Self::SerializeTuple;
        serialize_tuple_struct(&'static str, usize) -> Self::SerializeTupleStruct;
        serialize_tuple_variant(&'static str, u32, &'static str, usize) -> Self::SerializeTupleVariant;
        serialize_map(Option<usize>) -> Self::SerializeMap;
        serialize_struct(&'static str, usize) -> Self::SerializeStruct;
        serialize_struct_variant(&'static str, u32, &'static str, usize) -> Self::SerializeStructVariant;
    }

    fn serialize_some<T: Serialize + ?Sized>(self, _: &T) -> Result<(), sj::Error> {
        Err(refused())
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: &T,
    ) -> Result<(), sj::Error> {
        Err(refused())
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: &T,
    ) -> Result<(), sj::Error> {
        Err(refused())
    }
}
