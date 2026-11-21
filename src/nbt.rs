//! Minimal big-endian NBT reader/writer covering the tags the .litematic
//! format uses. Uncompressed, gzipped, and zlibped payloads are all handled by
//! the caller (the format wraps these bytes in gzip).

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    String(String),
    List(Vec<Value>),
    Compound(BTreeMap<String, Value>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

impl Value {
    pub fn id(&self) -> u8 {
        match self {
            Value::Byte(_) => 1,
            Value::Short(_) => 2,
            Value::Int(_) => 3,
            Value::Long(_) => 4,
            Value::Float(_) => 5,
            Value::Double(_) => 6,
            Value::ByteArray(_) => 7,
            Value::String(_) => 8,
            Value::List(_) => 9,
            Value::Compound(_) => 10,
            Value::IntArray(_) => 11,
            Value::LongArray(_) => 12,
        }
    }
}

pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    /// Current compound/list nesting depth, capped by `MAX_DEPTH`.
    depth: u32,
}

/// The nesting limit: a crafted or corrupt file cannot recurse the reader
/// into stack overflow.
pub const MAX_DEPTH: u32 = 512;

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self { Self { data, pos: 0, depth: 0 } }

    /// Cap a length read from the file by the bytes actually left, so a
    /// corrupt length cannot ask for a giant allocation before any bounds
    /// check happens.
    fn cap_len(&self, n: usize, min_bytes_per_item: usize) -> usize {
        let left = self.data.len() - self.pos;
        n.min(left / min_bytes_per_item)
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let out = self.data.get(self.pos..self.pos + n)?;
        self.pos += n;
        Some(out)
    }

    fn u16(&mut self) -> Option<u16> {
        let b = self.take(2)?;
        Some(u16::from_be_bytes([b[0], b[1]]))
    }
    fn i16(&mut self) -> Option<i16> { Some(self.u16()? as i16) }
    fn i32(&mut self) -> Option<i32> {
        let b = self.take(4)?;
        Some(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn i64(&mut self) -> Option<i64> {
        let b = self.take(8)?;
        Some(i64::from_be_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    /// One payload by tag id, with the payload's own name already read.
    pub fn payload(&mut self, tag: u8) -> Option<Value> {
        match tag {
            1 => Some(Value::Byte(self.take(1)?[0] as i8)),
            2 => Some(Value::Short(self.i16()?)),
            3 => Some(Value::Int(self.i32()?)),
            4 => Some(Value::Long(self.i64()?)),
            5 => {
                let b = self.take(4)?;
                Some(Value::Float(f32::from_be_bytes([b[0], b[1], b[2], b[3]])))
            }
            6 => {
                let b = self.take(8)?;
                Some(Value::Double(f64::from_be_bytes([
                    b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
                ])))
            }
            7 => {
                let n = self.i32()?;
                if n < 0 {
                    return None;
                }
                Some(Value::ByteArray(self.take(n as usize)?.to_vec()))
            }
            8 => {
                let n = self.u16()? as usize;
                let b = self.take(n)?;
                Some(Value::String(String::from_utf8_lossy(b).into_owned()))
            }
            9 => {
                let inner = *self.take(1)?.first()?;
                let n = self.i32()?;
                if n < 0 {
                    return None;
                }
                // Every list element costs at least its type byte, so cap the
                // count by the bytes left instead of trusting the length.
                let n = self.cap_len(n as usize, 1);
                self.depth += 1;
                if self.depth > MAX_DEPTH {
                    self.depth -= 1;
                    return None;
                }
                let mut out = Vec::new();
                for _ in 0..n {
                    match self.payload(inner) {
                        Some(v) => out.push(v),
                        None => {
                            self.depth -= 1;
                            return None;
                        }
                    }
                }
                self.depth -= 1;
                Some(Value::List(out))
            }
            10 => {
                self.depth += 1;
                if self.depth > MAX_DEPTH {
                    self.depth -= 1;
                    return None;
                }
                let body = self.compound_body();
                self.depth -= 1;
                Some(Value::Compound(body?))
            }
            11 => {
                let n = self.i32()?;
                if n < 0 {
                    return None;
                }
                let n = self.cap_len(n as usize, 4);
                let mut out = Vec::new();
                for _ in 0..n {
                    out.push(self.i32()?);
                }
                Some(Value::IntArray(out))
            }
            12 => {
                let n = self.i32()?;
                if n < 0 {
                    return None;
                }
                let n = self.cap_len(n as usize, 8);
                let mut out = Vec::new();
                for _ in 0..n {
                    out.push(self.i64()?);
                }
                Some(Value::LongArray(out))
            }
            _ => None,
        }
    }

    /// A compound's entries (without the leading type byte or trailing End).
    pub fn compound_body(&mut self) -> Option<BTreeMap<String, Value>> {
        let mut map = BTreeMap::new();
        loop {
            let tag = *self.take(1)?.first()?;
            if tag == 0 {
                return Some(map);
            }
            let n = self.u16()? as usize;
            let name = String::from_utf8_lossy(self.take(n)?).into_owned();
            map.insert(name, self.payload(tag)?);
        }
    }

    /// The whole file: a root compound.
    pub fn root(&mut self) -> Option<BTreeMap<String, Value>> {
        if *self.take(1)?.first()? != 10 {
            return None;
        }
        let n = self.u16()? as usize;
        let _ = String::from_utf8_lossy(self.take(n)?); // root name
        self.compound_body()
    }
}

fn put(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(bytes);
}

/// Write one payload by tag id, name already written by the caller.
pub fn write_payload(out: &mut Vec<u8>, v: &Value) {
    match v {
        Value::Byte(x) => put(out, &[*x as u8]),
        Value::Short(x) => put(out, &x.to_be_bytes()),
        Value::Int(x) => put(out, &x.to_be_bytes()),
        Value::Long(x) => put(out, &x.to_be_bytes()),
        Value::Float(x) => put(out, &x.to_be_bytes()),
        Value::Double(x) => put(out, &x.to_be_bytes()),
        Value::ByteArray(b) => {
            put(out, &(b.len() as i32).to_be_bytes());
            put(out, b);
        }
        Value::String(s) => {
            put(out, &(s.len() as u16).to_be_bytes());
            put(out, s.as_bytes());
        }
        Value::List(items) => {
            let inner = items.first().map(Value::id).unwrap_or(0);
            put(out, &[inner]);
            put(out, &(items.len() as i32).to_be_bytes());
            for i in items {
                write_payload(out, i);
            }
        }
        Value::Compound(map) => write_compound_body(out, map),
        Value::IntArray(xs) => {
            put(out, &(xs.len() as i32).to_be_bytes());
            for x in xs {
                put(out, &x.to_be_bytes());
            }
        }
        Value::LongArray(xs) => {
            put(out, &(xs.len() as i32).to_be_bytes());
            for x in xs {
                put(out, &x.to_be_bytes());
            }
        }
    }
}

pub fn write_compound_body(out: &mut Vec<u8>, map: &BTreeMap<String, Value>) {
    for (name, v) in map {
        put(out, &[v.id()]);
        put(out, &(name.len() as u16).to_be_bytes());
        put(out, name.as_bytes());
        write_payload(out, v);
    }
    put(out, &[0]);
}

/// Write a whole root compound document (empty root name, NBT file convention).
pub fn write_root(map: &BTreeMap<String, Value>) -> Vec<u8> {
    let mut out = Vec::new();
    put(&mut out, &[10]);
    put(&mut out, &0u16.to_be_bytes());
    write_compound_body(&mut out, map);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> BTreeMap<String, Value> {
        let mut inner = BTreeMap::new();
        inner.insert("b".into(), Value::Byte(-5));
        inner.insert("s".into(), Value::Short(300));
        inner.insert("i".into(), Value::Int(-7));
        inner.insert("l".into(), Value::Long(-1));
        inner.insert("f".into(), Value::Float(1.5));
        inner.insert("d".into(), Value::Double(-0.25));
        inner.insert("ba".into(), Value::ByteArray(vec![1, 2, 3]));
        inner.insert("str".into(), Value::String("hi".into()));
        inner.insert("list".into(), Value::List(vec![Value::Int(1), Value::Int(2)]));
        inner.insert("ia".into(), Value::IntArray(vec![9, -9]));
        inner.insert("la".into(), Value::LongArray(vec![1, 2, 3]));
        let mut root = BTreeMap::new();
        root.insert("".into(), Value::Compound(inner));
        root
    }

    #[test]
    fn nbt_round_trip_all_tags() {
        let s = sample();
        let bytes = write_root(&s);
        let back = Reader::new(&bytes).root().unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn nesting_is_capped_at_512() {
        // 600 nested compounds, each entry tag 10 with an empty name.
        let mut bytes = Vec::new();
        bytes.push(10);
        bytes.extend_from_slice(&0u16.to_be_bytes());
        for _ in 0..600 {
            bytes.extend_from_slice(&[10, 0, 0]);
        }
        bytes.push(0);
        assert!(Reader::new(&bytes).root().is_none(), "over the depth cap must fail, not overflow the stack");
    }

    #[test]
    fn array_lengths_are_capped_by_the_bytes_left() {
        // A list claiming 2^31-1 elements with no backing data: the reader
        // caps by the bytes left instead of pre-allocating.
        let mut bytes = vec![10u8];
        bytes.extend_from_slice(&0x7FFF_FFFFu32.to_be_bytes());
        let v = Reader::new(&bytes).payload(9).expect("a capped empty list is still a value");
        assert!(matches!(v, Value::List(l) if l.is_empty()));

        // The same claim end to end: the file loads, the entry fails cleanly.
        let mut full = vec![10u8];
        full.extend_from_slice(&0u16.to_be_bytes());
        full.extend_from_slice(&[9, 0, 1, b'l', 10]);
        full.extend_from_slice(&0x7FFF_FFFFu32.to_be_bytes());
        full.push(0);
        assert!(Reader::new(&full).root().is_none(), "no data behind the claim must fail, not allocate");
    }

    #[test]
    fn negative_array_lengths_fail() {
        assert!(Reader::new(&(-1i32).to_be_bytes()).payload(11).is_none());
        assert!(Reader::new(&(-1i64).to_be_bytes()).payload(12).is_none());

        // Through a real file: a negative IntArray entry kills the whole load.
        let mut full = vec![10u8];
        full.extend_from_slice(&0u16.to_be_bytes());
        full.extend_from_slice(&[11, 0, 1, b'x']);
        full.extend_from_slice(&(-1i32).to_be_bytes());
        full.push(0);
        assert!(Reader::new(&full).root().is_none());
    }

    #[test]
    fn list_of_compounds_round_trips() {
        let mut e = BTreeMap::new();
        e.insert("Name".into(), Value::String("stone".into()));
        let mut root = BTreeMap::new();
        root.insert("palette".into(), Value::List(vec![Value::Compound(e.clone())]));
        let bytes = write_root(&root);
        let back = Reader::new(&bytes).root().unwrap();
        assert_eq!(back, root);
    }
}
