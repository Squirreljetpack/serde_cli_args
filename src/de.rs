use super::{Error, Result};
use serde::de::{self, IntoDeserializer, MapAccess, SeqAccess, Visitor};
use std::{collections::HashMap, ffi::OsString, fmt::Display};

// todo:
// - last specified wins semantics

#[allow(unused)]
#[derive(Debug)]
pub struct Deserializer {
    pub(crate) internal: Vec<(OsString, bool)>,
    pub(crate) value_index: usize, // the index to parse concrete values at. When set to len, means not found (for key).
    pub(crate) current_key: Vec<String>,
    pub(crate) fields_stack: Vec<(&'static [&'static str], usize)>,
    pub(crate) deserializing_struct: bool, // when deserializing struct, our allowed keys come from fields_stack
    pub(crate) toggle: usize,              // additional scratch state,
    pub(crate) seq_delimiters: HashMap<String, char>, // todo: which sequences should be char delimited instead of supplied by repetition
    pub(crate) value_char_index: usize, // todo: read char sequences and joined bool keys
}

impl Deserializer {
    pub fn new(args: Vec<OsString>) -> Self {
        Deserializer {
            internal: args.into_iter().map(|s| (s, true)).collect(),
            value_index: 0,
            current_key: Vec::new(),
            fields_stack: Vec::new(),
            deserializing_struct: false,
            seq_delimiters: HashMap::new(),
            value_char_index: 0,
            toggle: 0,
        }
    }

    /// --{}, self.current_key.join("-")
    /// if first segment is len 1, then abbreviates to: -
    fn get_current_key_string(&self) -> String {
        if self.current_key.is_empty() {
            return String::new();
        } else if self.current_key[0].len() == 1 {
            format!("-{}", self.current_key.join("-"))
        } else {
            format!("--{}", self.current_key.join("-"))
        }
    }

    // -- p1 - p2 =
    fn current_key_len(&self) -> usize {
        if self.current_key.is_empty() {
            return 0;
        }

        let dash_prefix = if self.current_key[0].len() == 1 { 1 } else { 2 };
        let segments_len: usize = self.current_key.iter().map(|s| s.len()).sum();
        let separators = self.current_key.len().saturating_sub(1); // '-' between parts

        dash_prefix + segments_len + separators + 1 // =
    }

    fn len(&self) -> usize {
        self.internal.len()
    }

    fn set_no_key(&mut self) {
        self.value_index = self.len() + 1;
    }
    fn no_key(&self) -> bool {
        self.value_index == self.len() + 1
    }

    fn available(&self, idx: usize) -> bool {
        idx < self.len() && self.internal[idx].1
    }

    fn parse_error(&self, e: impl Display) -> Error {
        Error::ParseError(
            self.value_index,
            self.internal
                .get(self.value_index)
                .map(|x| x.1.to_string())
                .unwrap_or_default(),
            e.to_string(),
        )
    }
    fn oob(&self) -> Error {
        Error::OOB(self.get_current_key_string())
    }
}

macro_rules! deserialize_primitive {
    ($method:ident, $visit:ident) => {
        fn $method<V>(self, visitor: V) -> Result<V::Value>
        where
            V: Visitor<'de>,
        {
            if self.value_index >= self.internal.len() {
                return Err(self.oob());
            }
            // consume value
            let available = self.internal[self.value_index].1;
            self.internal[self.value_index].1 = false;
            let val = &self.internal[self.value_index].0;
            let s = val.to_string_lossy();

            let target = if available {
                &s
            } else {
                &s[self.current_key_len()..]
            };

            visitor.$visit(target.parse().map_err(|e| self.parse_error(e))?)
        }
    };
}

impl<'de, 'a> de::Deserializer<'de> for &'a mut Deserializer {
    type Error = Error;

    deserialize_primitive!(deserialize_i8, visit_i8);
    deserialize_primitive!(deserialize_i16, visit_i16);
    deserialize_primitive!(deserialize_i32, visit_i32);
    deserialize_primitive!(deserialize_i64, visit_i64);
    deserialize_primitive!(deserialize_u8, visit_u8);
    deserialize_primitive!(deserialize_u16, visit_u16);
    deserialize_primitive!(deserialize_u32, visit_u32);
    deserialize_primitive!(deserialize_u64, visit_u64);
    deserialize_primitive!(deserialize_f32, visit_f32);
    deserialize_primitive!(deserialize_f64, visit_f64);

    fn deserialize_bool<V>(self, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        if self.no_key() {
            visitor.visit_bool(false)
        } else if self.value_index >= self.len() {
            assert!(self.value_index == self.len());
            visitor.visit_bool(true)
        } else {
            // parse a string --key=true
            let available = self.internal[self.value_index].1;
            let val = &self.internal[self.value_index].0;
            let s = val.to_string_lossy();

            let target = if available {
                // don't consume
                // exact key parses to true
                return visitor.visit_bool(true);
            } else {
                &s[self.current_key_len()..]
            };

            visitor.visit_bool(target.parse().map_err(|e| self.parse_error(e))?)
        }
    }

    fn deserialize_char<V>(self, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        if self.value_index >= self.internal.len() {
            return Err(self.oob());
        }
        // consume value
        let available = self.internal[self.value_index].1;
        self.internal[self.value_index].1 = false;
        let val = &self.internal[self.value_index].0;
        let s = val.to_string_lossy();

        let target = if available {
            &s
        } else {
            &s[self.current_key_len()..]
        };

        let mut chars = target.chars();
        let c = chars
            .next()
            .ok_or(self.parse_error("Expected a single char"))?; // todo: save position within word
        if chars.next().is_some() {
            return Err(self.parse_error("Expected a single char"));
        }
        visitor.visit_char(c)
    }

    fn deserialize_str<V>(self, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        if self.value_index >= self.internal.len() {
            return Err(self.oob());
        }
        // consume value
        let available = self.internal[self.value_index].1;
        self.internal[self.value_index].1 = false;
        let val = &self.internal[self.value_index].0;
        let s = val.to_string_lossy();

        let target = if available {
            &s
        } else {
            &s[self.current_key_len()..]
        };

        visitor.visit_str(target)
    }

    fn deserialize_string<V>(self, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        self.deserialize_str(visitor)
    }

    fn deserialize_bytes<V>(self, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        if self.value_index >= self.internal.len() {
            return Err(self.oob());
        }
        // consume value
        let available = self.internal[self.value_index].1;
        self.internal[self.value_index].1 = false;
        let val = &self.internal[self.value_index].0;

        let target = if available {
            val
        } else {
            &OsString::from(&val.to_string_lossy()[self.current_key_len()..])
        };

        visitor.visit_bytes(target.as_encoded_bytes())
    }

    fn deserialize_byte_buf<V>(self, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        self.deserialize_bytes(visitor)
    }

    fn deserialize_option<V>(self, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        if self.no_key() {
            visitor.visit_none()
        } else if self.value_index >= self.len() {
            visitor.visit_some(self)
        } else {
            let available = self.internal[self.value_index].1;
            let val = &self.internal[self.value_index].0;
            let s = val.to_string_lossy();

            let target = if available {
                &s
            } else {
                &s[self.current_key_len()..]
            };

            if target.is_empty() {
                self.internal[self.value_index].1 = false; // consume empty
                visitor.visit_none()
            } else {
                visitor.visit_some(self)
            }
        }
    }

    fn deserialize_unit<V>(self, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        visitor.visit_unit()
    }

    fn deserialize_unit_struct<V>(self, _name: &'static str, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        visitor.visit_unit()
    }

    fn deserialize_newtype_struct<V>(self, _name: &'static str, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_seq<V>(self, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        let key = self.get_current_key_string();
        let mut indices = Vec::new();
        let mut iter = self.internal.iter_mut().enumerate().peekable();

        while let Some((i, (val, available))) = iter.next() {
            if !*available && i + 1 != self.value_index
            // the key was marked unavailable
            {
                continue;
            }

            let s = val.to_string_lossy();
            if s == key || s.split('=').next() == Some(&key as &str) {
                // reserve
                *available = false;
                indices.push((i, s == key));
                if s == key {
                    if let Some((_, (_val, available))) = iter.next() {
                        // reserve the next
                        if !*available {
                            return Err(Error::SequenceCollision);
                        }
                        *available = false
                    }
                }
            }
        }
        visitor.visit_seq(CustomSeqAccessor {
            de: self,
            indices,
            current_idx: 0,
        })
    }

    fn deserialize_struct<V>(
        self,
        _name: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        self.fields_stack.push((fields, 0));
        let old_mode = self.deserializing_struct;
        self.deserializing_struct = true;
        let result = visitor.visit_map(&mut *self);
        self.deserializing_struct = old_mode;
        self.fields_stack.pop();
        result
    }

    fn deserialize_map<V>(self, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        visitor.visit_map(self)
    }

    fn deserialize_enum<V>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        visitor.visit_enum(self)
    }

    fn deserialize_identifier<V>(self, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        self.deserialize_str(visitor)
    }

    fn deserialize_any<V>(self, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        if self.value_index >= self.internal.len() {
            return visitor.visit_none(); // we don't know if we should visit none or bool...
        }
        // consume value
        let available = self.internal[self.value_index].1;
        self.internal[self.value_index].1 = false;
        let val = &self.internal[self.value_index].0;
        let s = val.to_string_lossy();

        let _target = if available {
            &s
        } else {
            &s[self.current_key_len()..]
        };

        // even this is never going to work unless we always use the same numeric type
        // if self.is_next_numeric()? {
        //     self.deserialize_i64(visitor)
        // } else {
        //     self.deserialize_string(visitor)
        // }

        // traversal-based ending: find all children of current_prefix: this is all keys which are exactly "current_prefix + field" or, "current_prefix + nodash". Then, if in struct, also dispatch to any remaining keys.
        // Any remaining, we emit the base key, then enter deserializing struct (no hashmaps).
        // although wondering how even a self-describing handles options in flattened.
        // to deserialize all "sibling" keys until no more remain? Already this cannot capture Option.

        Err(Error::Message("deserialize_any not supported".into()))
    }

    serde::forward_to_deserialize_any! {
        tuple tuple_struct ignored_any
    }
}

impl<'de, 'a> MapAccess<'de> for &'a mut Deserializer {
    type Error = Error;

    fn next_key_seed<K>(&mut self, seed: K) -> Result<Option<K::Value>>
    where
        K: de::DeserializeSeed<'de>,
    {
        let current_prefix = self.get_current_key_string();

        let mut found = None;
        if self.deserializing_struct
            && let (fields, start) = self.fields_stack.last().expect("Field stack underflow")
            && *start >= fields.len()
        {
            return Ok(None);
        }

        for (mut i, (os_s, available)) in self.internal.iter().enumerate() {
            if !*available {
                continue;
            }

            let s = os_s.to_string_lossy();

            let stripped = if self.current_key.is_empty() {
                if let Some(v) = s.strip_prefix("--") {
                    v
                } else if let Some(v) = s.strip_prefix('-') {
                    v
                } else {
                    continue;
                }
            } else {
                let prefix = format!("{}-", current_prefix);
                match s.strip_prefix(&prefix) {
                    Some(v) => v,
                    None => continue,
                }
            };

            // the "processed" key --ab-cd=value -> cd
            let (mut before, has_eq) = match stripped.split_once('=') {
                Some((left, _)) => (left, true),
                None => (stripped.as_ref(), false),
            };
            if before.is_empty() {
                return Err(Error::TrailingDash);
            }

            if self.deserializing_struct {
                let (fields, start) = match self.fields_stack.last() {
                    Some(f) => *f,
                    None => continue,
                };

                if fields[start] != before {
                    continue;
                }
            } else {
                if let Some((b, _)) = before.split_once('-') {
                    // we want to return the b key, and expect the deserializer to follow up with deserialize_struct searching for its descendants.
                    before = b;
                    i = self.internal.len();
                }
            }

            found = Some((i, before.to_string(), has_eq));
            break;
        }

        if let Some((idx, key_str, has_eq)) = found {
            if idx != self.internal.len() {
                // consume key
                self.internal[idx].1 = false;
                if has_eq {
                    self.value_index = idx;
                } else {
                    if !self.available(idx + 1) {
                        return Err(Error::MissingValue);
                    }
                    self.value_index = idx + 1;
                }

                // increment found fields
                if self.deserializing_struct {
                    self.fields_stack.last_mut().unwrap().1 += 1;
                }
            } else {
                self.set_no_key(); // not strictly necessary
            }

            // update current key
            self.current_key.push(key_str.clone());
            seed.deserialize(key_str.into_deserializer()).map(Some)
        } else if self.deserializing_struct {
            // increment found fields and current key
            let (fields, start) = self.fields_stack.last_mut().expect("Field stack underflow");
            assert!(*start < fields.len());
            let key_str = fields[*start].to_string();
            self.current_key.push(key_str.clone());
            *start += 1;
            self.set_no_key();
            seed.deserialize(key_str.into_deserializer()).map(Some)
        } else {
            Ok(None)
        }
    }

    fn next_value_seed<V>(&mut self, seed: V) -> Result<V::Value>
    where
        V: de::DeserializeSeed<'de>,
    {
        let old_mode = self.deserializing_struct;
        self.deserializing_struct = self.toggle == 1;
        self.toggle = 0;
        let res = seed.deserialize(&mut **self);
        self.current_key.pop().expect("Stack underflow");
        self.deserializing_struct = old_mode;
        res
    }
}

struct CustomSeqAccessor<'a> {
    de: &'a mut Deserializer,
    indices: Vec<(usize, bool)>,
    current_idx: usize,
}

impl<'de, 'a> SeqAccess<'de> for CustomSeqAccessor<'a> {
    type Error = Error;
    fn next_element_seed<T>(&mut self, seed: T) -> Result<Option<T::Value>>
    where
        T: de::DeserializeSeed<'de>,
    {
        if self.current_idx >= self.indices.len() {
            return Ok(None);
        }
        let (mut idx, whole) = self.indices[self.current_idx];
        if whole {
            idx += 1;
            self.de.value_index = idx;
            self.de.internal[self.de.value_index].1 = true;
        } else {
            self.de.value_index = idx;
        }
        self.current_idx += 1;
        seed.deserialize(&mut *self.de).map(Some)
    }
}

impl<'de, 'a> de::EnumAccess<'de> for &'a mut Deserializer {
    type Error = Error;
    type Variant = Self;

    fn variant_seed<V>(self, seed: V) -> Result<(V::Value, Self::Variant)>
    where
        V: de::DeserializeSeed<'de>,
    {
        let val = seed.deserialize(&mut *self)?;
        Ok((val, self))
    }
}

impl<'de, 'a> de::VariantAccess<'de> for &'a mut Deserializer {
    type Error = Error;
    fn unit_variant(self) -> Result<()> {
        Ok(())
    }
    fn newtype_variant_seed<T>(self, seed: T) -> Result<T::Value>
    where
        T: de::DeserializeSeed<'de>,
    {
        seed.deserialize(self)
    }
    fn tuple_variant<V>(self, _len: usize, visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        de::Deserializer::deserialize_seq(self, visitor)
    }
    fn struct_variant<V>(self, fields: &'static [&'static str], visitor: V) -> Result<V::Value>
    where
        V: Visitor<'de>,
    {
        de::Deserializer::deserialize_struct(self, "", fields, visitor)
    }
}
