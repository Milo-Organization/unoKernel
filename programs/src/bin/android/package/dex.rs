//! Reads DEX files, which have the code of apps.

use super::Result;
use super::bytes::{Reader, byte, part, short, size, text_of, units, word};
use alloc::string::String;
use alloc::vec::Vec;

/// Stands for nothing where a number could be.
pub const NONE: u32 = u32::MAX;

/// A list in the file: how long it is, and where it starts.
#[derive(Clone, Copy, Default)]
struct List {
    count: usize,
    place: usize,
}

pub struct Dex {
    data: Vec<u8>,
    texts: List,
    types: List,
    shapes: List,
    fields: List,
    methods: List,
    classes: List,
}

/// A field or a method, as code names it.
pub struct Member {
    pub class: u32,
    /// The type of a field, or the shape of a method.
    pub kind: u32,
    pub name: u32,
}

pub struct ClassEntry {
    pub kind: u32,
    pub flags: u32,
    pub parent: u32,
    pub interfaces: Vec<u32>,
    data: usize,
    values: usize,
}

pub struct FieldEntry {
    pub field: u32,
    pub flags: u32,
}

pub struct MethodEntry {
    pub method: u32,
    pub flags: u32,
    /// Where its code is, or zero.
    pub code: usize,
}

#[derive(Default)]
pub struct ClassData {
    pub static_fields: Vec<FieldEntry>,
    pub fields: Vec<FieldEntry>,
    /// Methods that always mean the same code, and those that a class can replace.
    pub direct: Vec<MethodEntry>,
    pub replaceable: Vec<MethodEntry>,
}

/// A part of a method that something watches for errors.
pub struct Watch {
    pub start: u32,
    pub end: u32,
    /// The types of the errors, and where to go on. `NONE` stands for every error.
    pub handlers: Vec<(u32, u32)>,
}

pub struct Code {
    pub registers: usize,
    pub inputs: usize,
    /// The instructions, in units of 16 bits.
    pub units: Vec<u16>,
    pub watches: Vec<Watch>,
}

/// What a static field starts with.
#[derive(Clone, Debug, PartialEq)]
pub enum Start {
    Number(i64),
    Float(f32),
    Double(f64),
    Text(u32),
    Type(u32),
    Null,
    /// Only annotations have these.
    Other,
}

impl Dex {
    pub fn new(data: Vec<u8>) -> Result<Self> {
        let start = part(&data, 0, 112)?;
        if &start[..4] != b"dex\n" || word(start, 40)? != 0x1234_5678 {
            return Err("the app's code has an unknown format");
        }
        let list = |place: usize, each: usize| -> Result<List> {
            let list = List {
                count: size(&data, place)?,
                place: size(&data, place + 4)?,
            };
            let length = list.count.checked_mul(each).ok_or("the app is damaged")?;
            part(&data, list.place, length)?;
            Ok(list)
        };
        Ok(Self {
            texts: list(56, 4)?,
            types: list(64, 4)?,
            shapes: list(72, 12)?,
            fields: list(80, 8)?,
            methods: list(88, 8)?,
            classes: list(96, 32)?,
            data,
        })
    }

    fn entry(&self, list: List, number: u32, each: usize) -> Result<usize> {
        let number = number as usize;
        if number >= list.count {
            return Err("the app's code names something that is not there");
        }
        Ok(list.place + number * each)
    }

    pub fn text_count(&self) -> usize {
        self.texts.count
    }

    pub fn type_count(&self) -> usize {
        self.types.count
    }

    pub fn field_count(&self) -> usize {
        self.fields.count
    }

    pub fn method_count(&self) -> usize {
        self.methods.count
    }

    pub fn units(&self, text: u32) -> Result<Vec<u16>> {
        let place = size(&self.data, self.entry(self.texts, text, 4)?)?;
        let mut reader = Reader {
            data: &self.data,
            place,
        };
        reader.number()?;
        let rest = self.data.get(reader.place..).unwrap_or(&[]);
        let end = rest.iter().position(|&byte| byte == 0);
        Ok(units(&rest[..end.ok_or("the app is damaged")?]))
    }

    pub fn text(&self, text: u32) -> Result<String> {
        Ok(text_of(&self.units(text)?))
    }

    /// The name of a type, such as "Ljava/lang/String;" or "[I".
    pub fn type_name(&self, kind: u32) -> Result<String> {
        self.text(word(&self.data, self.entry(self.types, kind, 4)?)?)
    }

    /// The types that a method takes, and the one that it returns.
    pub fn shape(&self, shape: u32) -> Result<(Vec<u32>, u32)> {
        let place = self.entry(self.shapes, shape, 12)?;
        let inputs = self.type_list(size(&self.data, place + 8)?)?;
        Ok((inputs, word(&self.data, place + 4)?))
    }

    /// The same as a text: "(ILjava/lang/String;)V".
    pub fn shape_name(&self, shape: u32) -> Result<String> {
        let (inputs, output) = self.shape(shape)?;
        let mut name = String::from("(");
        for input in inputs {
            name.push_str(&self.type_name(input)?);
        }
        name.push(')');
        name.push_str(&self.type_name(output)?);
        Ok(name)
    }

    fn type_list(&self, place: usize) -> Result<Vec<u32>> {
        if place == 0 {
            return Ok(Vec::new());
        }
        let count = size(&self.data, place)?;
        let all = part(&self.data, place + 4, count.saturating_mul(2))?;
        let types = all.as_chunks::<2>().0.iter();
        Ok(types.map(|&two| u16::from_le_bytes(two).into()).collect())
    }

    fn member(&self, list: List, number: u32) -> Result<Member> {
        let place = self.entry(list, number, 8)?;
        Ok(Member {
            class: short(&self.data, place)? as u32,
            kind: short(&self.data, place + 2)? as u32,
            name: word(&self.data, place + 4)?,
        })
    }

    pub fn field(&self, field: u32) -> Result<Member> {
        self.member(self.fields, field)
    }

    pub fn method(&self, method: u32) -> Result<Member> {
        self.member(self.methods, method)
    }

    pub fn classes(&self) -> impl Iterator<Item = Result<ClassEntry>> {
        (0..self.classes.count).map(|number| {
            let place = self.classes.place + number * 32;
            let field = |at: usize| word(&self.data, place + at * 4);
            Ok(ClassEntry {
                kind: field(0)?,
                flags: field(1)?,
                parent: field(2)?,
                interfaces: self.type_list(field(3)? as usize)?,
                data: field(6)? as usize,
                values: field(7)? as usize,
            })
        })
    }

    pub fn class_data(&self, class: &ClassEntry) -> Result<ClassData> {
        if class.data == 0 {
            return Ok(ClassData::default());
        }
        let mut reader = Reader {
            data: &self.data,
            place: class.data,
        };
        let mut counts = [0; 4];
        for count in &mut counts {
            *count = reader.number()?;
        }
        let mut fields = [Vec::new(), Vec::new()];
        for (list, count) in fields.iter_mut().zip(counts) {
            let mut field = 0_u32;
            for _ in 0..count {
                field = field.wrapping_add(reader.number()?);
                let flags = reader.number()?;
                list.push(FieldEntry { field, flags });
            }
        }
        let mut methods = [Vec::new(), Vec::new()];
        for (list, &count) in methods.iter_mut().zip(&counts[2..]) {
            let mut method = 0_u32;
            for _ in 0..count {
                method = method.wrapping_add(reader.number()?);
                list.push(MethodEntry {
                    method,
                    flags: reader.number()?,
                    code: reader.number()? as usize,
                });
            }
        }
        let ([static_fields, fields], [direct, replaceable]) = (fields, methods);
        Ok(ClassData {
            static_fields,
            fields,
            direct,
            replaceable,
        })
    }

    /// What the static fields of a class start with. The last ones can be missing, and
    /// those start with zero.
    pub fn starts(&self, class: &ClassEntry) -> Result<Vec<Start>> {
        if class.values == 0 {
            return Ok(Vec::new());
        }
        let mut reader = Reader {
            data: &self.data,
            place: class.values,
        };
        let count = reader.number()?;
        let mut starts = Vec::new();
        for _ in 0..count {
            starts.push(start(&mut reader, 0)?);
        }
        Ok(starts)
    }

    pub fn code(&self, place: usize) -> Result<Code> {
        let data = &self.data;
        let watch_count = short(data, place + 6)?;
        let count = size(data, place + 12)?;
        let all = part(data, place + 16, count.saturating_mul(2))?;
        let units = all.as_chunks::<2>().0.iter();
        let units: Vec<u16> = units.map(|&two| u16::from_le_bytes(two)).collect();
        let mut watches = Vec::new();
        // The table starts at a multiple of four.
        let table = place + 16 + (count + count % 2) * 2;
        let handlers = table + watch_count * 8;
        for number in 0..watch_count {
            let entry = table + number * 8;
            let start = word(data, entry)?;
            let mut reader = Reader {
                data,
                place: handlers + short(data, entry + 6)?,
            };
            let count = reader.signed()?;
            let mut own = Vec::new();
            for _ in 0..count.unsigned_abs() {
                own.push((reader.number()?, reader.number()?));
            }
            if count <= 0 {
                own.push((NONE, reader.number()?));
            }
            watches.push(Watch {
                start,
                end: start.saturating_add(short(data, entry + 4)? as u32),
                handlers: own,
            });
        }
        Ok(Code {
            registers: short(data, place)?,
            inputs: short(data, place + 2)?,
            units,
            watches,
        })
    }
}

/// Reads one value. The first byte says what it is, and how many bytes it has.
fn start(reader: &mut Reader, depth: usize) -> Result<Start> {
    let first = reader.byte()?;
    let (kind, more) = (first & 31, usize::from(first >> 5));
    if depth > 20 {
        return Err("the app is damaged");
    }
    // Annotations are of no use here, but have to be skipped.
    match kind {
        0x1C => {
            for _ in 0..reader.number()? {
                start(reader, depth + 1)?;
            }
            return Ok(Start::Other);
        }
        0x1D => {
            reader.number()?;
            for _ in 0..reader.number()? {
                reader.number()?;
                start(reader, depth + 1)?;
            }
            return Ok(Start::Other);
        }
        0x1E => return Ok(Start::Null),
        0x1F => return Ok(Start::Number(i64::from(more != 0))),
        _ => {}
    }
    let mut bytes = [0; 8];
    for (place, target) in bytes.iter_mut().enumerate().take(more + 1) {
        *target = byte(reader.data, reader.place + place)?;
    }
    reader.place += more + 1;
    let empty = 64 - 8 * (more as u32 + 1);
    let number = u64::from_le_bytes(bytes);
    Ok(match kind {
        // Whole numbers lack their highest bytes if those say nothing new.
        0x00 | 0x02 | 0x04 | 0x06 => Start::Number((number << empty) as i64 >> empty),
        0x03 => Start::Number(number as i64),
        // Those with a point lack their lowest ones.
        0x10 => Start::Float(f32::from_bits((number << empty >> 32) as u32)),
        0x11 => Start::Double(f64::from_bits(number << empty)),
        0x17 => Start::Text(number as u32),
        0x18 => Start::Type(number as u32),
        _ => Start::Other,
    })
}
