For primitive types,
	deserialize_bool(&mut self, visitor: V) -> Result<V::Value>
	deserialize_i8, deserialize_i16, deserialize_i32, deserialize_i64 (signed integers)
	deserialize_u8, deserialize_u16, deserialize_u32, deserialize_u64 (unsigned integers)
	deserialize_f32, deserialize_f64 (floating points)
	deserialize_char(&mut self, visitor: V)
	deserialize_str(&mut self, visitor: V)
	deserialize_string(&mut self, visitor: V)
	deserialize_bytes(&mut self, visitor: V)
	deserialize_byte_buf(&mut self, visitor: V)

	look at our current item (the osstring at our value index). Apply to_string_lossy to it, then parse from the string in the standard way. Except for bytes, where we just pass directly.

deserialize_option(&mut self, visitor: V) → for Option<T>

deserialize_unit(&mut self, visitor: V) → for ()
succeed with no effect

deserialize_unit_struct(&mut self, name: &str, visitor: V) → for struct Foo;
succeed with no effect

deserialize_newtype_struct(&mut self, name: &str, visitor: V) → for struct Foo(T);
defer to inner

deserialize_seq(&mut self, visitor: V) → for sequences (Vec<T>, arrays)
look for all "instances" of current-key in the our internal vec. Precisely, this is all available values which, after applying to_string_lossy, are either exactly = ""{current-key}", or start with "{current-key}=". Then we deserialize each of these in sequence.  

deserialize_tuple(&mut self, len: usize, visitor: V) → for fixed-size tuples
same as above, (ignoring any which exceed)

deserialize_tuple_struct(&mut self, name: &str, len: usize, visitor: V) → for named tuple structs
same as above, (ignoring any which exceed)

deserialize_map(&mut self, visitor: V) → for maps/dictionaries (HashMap<K, V>)
defer to our mapaccess impl

deserialize_struct(&mut self, name: &str, fields: &[&str], visitor: V) → for named structs
Save the fields as a new vec in our stack, set deserializing_struct=true and defer to our mapaccess impl.
Afterward, set deserializing_struct to false.

deserialize_enum(&mut self, name: &str, variants: &[&str], visitor: V) → for enums
Consume the current value (same way as next_value_seed), it should be one of the variant names, otherwise error

impl VariantAccess and VariantAccess for our Deserializer should be fairly straightforward.

impl MapAccess for our Deserializer:
	next_key_seed:
	1. find the key:
		the set of candidate values is internal_vec.filter_map(|(s, available)| available.then_some(s.strip_prefix("{current-key}")).flatten())
		if deserializing_struct is true:
			the set of candidate values must further be filtered as follows. Let t = left side of s.split(=), or s itself if no = in s, and we accept t if t is contained in the last vec of our steck.
		If our value contained =, set availability of the value to false, strip the = and everything after, and return the value as our key.
		Otherwise, check that the immediate successor in our internal vec is available. If available, mark availability of current value to false, and increment our value index. otherwise error.
		In both cases, before we return, we also need to push the key to current-key.

	next_value_seed:
		simply check if value index is available.
		If available, mark it unavailable and use it.
		Otherwise, let split off everything before and including the first = (which is guaranteed to exist) from that value and call seed.deserialize(value.into_deserializer())
		before returning, pop from current-key (assert that this succeeds).


MyStruct {
	a: usize
	b: Nested
	c: Option<char>
	d: bool
}
Nested {
	a: usize
	b: Vec<usize>
	c: HashMap<String, String>
}