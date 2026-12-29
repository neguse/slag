//! Reads the `//TEST_INPUT:` lines, which describe the parameters of a compute test.

/// A parameter value, with a flag for the values that upstream dumps after the run.
#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    pub value: Value,
    pub is_output: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// Plain data in 32-bit words.
    Data(Data),
    Buffer(Buffer),
    Texture(Texture),
    Sampler(Sampler),
    TextureSampler(Texture, Sampler),
    AccelerationStructure,
    Aggregate(Vec<Field>),
    Array(Vec<Input>),
    /// A constant buffer, a parameter block, or a value behind an interface.
    Object {
        type_name: Option<String>,
        content: Box<Input>,
    },
    /// A value whose type arguments are given, or `__Dynamic` for dynamic dispatch.
    Specialize {
        types: Vec<String>,
        content: Box<Input>,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    pub words: Vec<u32>,
    /// Word offsets that hold the 64-bit address of a named buffer.
    pub addresses: Vec<(usize, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Buffer {
    /// Bytes for each element, or 0 for a buffer without a structure.
    pub stride: usize,
    pub count: usize,
    pub counter: Option<u32>,
    pub format: Option<String>,
    pub data: Data,
    /// Whether it is behind a handle that lets the shader only read.
    pub is_only_read: bool,
}

impl Buffer {
    /// Returns the initial memory, in whole words.
    ///
    /// The lines give one value for each element of 1 or 2 bytes, and one word for everything else.
    pub fn words(&self) -> Vec<u32> {
        let mut words = match self.stride {
            1 | 2 => {
                let mask = u32::MAX >> (32 - self.stride * 8);
                let pack = |values: &[u32]| {
                    let places = values.iter().zip((0..).step_by(self.stride * 8));
                    places.fold(0, |word, (value, shift)| word | (value & mask) << shift)
                };
                self.data.words.chunks(4 / self.stride).map(pack).collect()
            }
            _ => self.data.words.clone(),
        };
        let wanted = (self.count * self.stride).div_ceil(4);
        words.resize(words.len().max(wanted), 0);
        words
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Content {
    Zero,
    One,
    Chessboard,
    Gradient,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Texture {
    pub dimension: usize,
    pub is_cube: bool,
    pub is_writable: bool,
    pub is_depth: bool,
    /// 0 for a texture that is not an array.
    pub array_length: usize,
    pub size: usize,
    /// 0 for the full chain.
    pub mip_count: usize,
    pub sample_count: usize,
    pub format: String,
    pub content: Content,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sampler {
    pub compares: bool,
    pub is_point: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// A path such as `a.b[1]`. A field without a name binds by its position.
    pub name: Option<String>,
    pub input: Input,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Conformance {
    pub derived: String,
    pub base: String,
    pub id: Option<u32>,
}

/// All inputs of one test file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inputs {
    pub fields: Vec<Field>,
    pub global_types: Vec<String>,
    pub entry_types: Vec<String>,
    pub conformances: Vec<Conformance>,
}

/// Reads every `TEST_INPUT` line of a file.
pub fn parse(source: &str) -> Result<Inputs, String> {
    let mut inputs = Inputs::default();
    let mut open: Vec<Parent> = Vec::new();
    for (number, line) in (1..).zip(source.lines()) {
        let Some(comment) = line.trim_start().strip_prefix("//") else {
            continue;
        };
        let Some(content) = comment
            .trim_start_matches('/')
            .trim()
            .strip_prefix("TEST_INPUT:")
        else {
            continue;
        };
        tokenize(content)
            .and_then(|tokens| Reader { tokens, at: 0 }.line(&mut inputs, &mut open))
            .map_err(|error| format!("line {number}: {error} in `{}`", content.trim()))?;
    }
    while let Some(parent) = open.pop() {
        parent.close(&mut inputs, &mut open);
    }
    for field in &mut inputs.fields {
        if let (Some(name), Value::Buffer(buffer)) = (&field.name, &mut field.input.value) {
            buffer.is_only_read = is_only_read(source, name);
        }
    }
    Ok(inputs)
}

/// Whether the source declares a handle with this name for something that shaders cannot write.
///
/// The reflection shows every handle as two numbers, so only the declaration tells which descriptor it needs.
fn is_only_read(source: &str, name: &str) -> bool {
    source.split(';').any(|text| {
        let before = text.trim_end().strip_suffix(name).unwrap_or_default();
        let line = before.lines().last().unwrap_or_default();
        let writes = ["RW", "Append", "Consume", "RasterizerOrdered"];
        line.ends_with(char::is_whitespace)
            && line.contains("Handle")
            && !writes.iter().any(|word| line.contains(word))
    })
}

/// A `begin_array` or `begin_object` that waits for its `end`.
struct Parent {
    name: Option<String>,
    is_output: bool,
    /// `None` for an array, and the type name for an object.
    object: Option<Option<String>>,
    children: Vec<Field>,
}

impl Parent {
    fn close(self, inputs: &mut Inputs, open: &mut [Parent]) {
        let value = match self.object {
            None => Value::Array(self.children.into_iter().map(|child| child.input).collect()),
            Some(type_name) => Value::Object {
                type_name,
                content: Box::new(Input::new(Value::Aggregate(self.children))),
            },
        };
        let field = Field {
            name: self.name,
            input: Input {
                value,
                is_output: self.is_output,
            },
        };
        add(field, inputs, open);
    }
}

fn add(field: Field, inputs: &mut Inputs, open: &mut [Parent]) {
    match open.last_mut() {
        Some(parent) => parent.children.push(field),
        None => inputs.fields.push(field),
    }
}

impl Input {
    fn new(value: Value) -> Self {
        Input {
            value,
            is_output: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Word(String),
    Int(u32),
    Float(f32),
    Half(f32),
    Mark(char),
}

fn tokenize(text: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut rest = text.trim_start();
    while let Some(first) = rest.chars().next() {
        let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let mut end = first.len_utf8();
        if first == '/' && rest.starts_with("//") {
            break;
        }
        if first.is_ascii_digit()
            || (first == '.' && rest[1..].starts_with(|c: char| c.is_ascii_digit()))
        {
            let bytes = rest.as_bytes();
            // An exponent may have a sign, and a hexadecimal number has no exponent.
            let is_hex = rest.starts_with("0x") || rest.starts_with("0X");
            while end < bytes.len() {
                let signed =
                    !is_hex && b"eE".contains(&bytes[end - 1]) && b"+-".contains(&bytes[end]);
                if !signed && !is_word(bytes[end] as char) && bytes[end] != b'.' {
                    break;
                }
                end += 1;
            }
            tokens.push(
                number(&rest[..end]).ok_or_else(|| format!("bad number `{}`", &rest[..end]))?,
            );
        } else if is_word(first) {
            end = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
            tokens.push(Token::Word(rest[..end].to_string()));
        } else {
            tokens.push(Token::Mark(first));
        }
        rest = rest[end..].trim_start();
    }
    Ok(tokens)
}

fn number(text: &str) -> Option<Token> {
    let plain = text.trim_end_matches(['u', 'U']);
    if let Some(digits) = plain.strip_prefix("0x").or(plain.strip_prefix("0X")) {
        return u64::from_str_radix(digits, 16)
            .ok()
            .map(|value| Token::Int(value as u32));
    }
    if plain.bytes().all(|byte| byte.is_ascii_digit()) {
        return plain
            .parse()
            .ok()
            .map(|value: u64| Token::Int(value as u32));
    }
    match text.strip_suffix(['h', 'H']) {
        Some(half) => half.parse().ok().map(Token::Half),
        None => text
            .trim_end_matches(['f', 'F'])
            .parse()
            .ok()
            .map(Token::Float),
    }
}

struct Reader {
    tokens: Vec<Token>,
    at: usize,
}

impl Reader {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn eat(&mut self, mark: char) -> bool {
        let found = self.peek() == Some(&Token::Mark(mark));
        self.at += found as usize;
        found
    }

    fn need(&mut self, mark: char) -> Result<(), String> {
        match self.eat(mark) {
            true => Ok(()),
            false => Err(format!("expected `{mark}`")),
        }
    }

    fn eat_word(&mut self, word: &str) -> bool {
        let found = matches!(self.peek(), Some(Token::Word(found)) if found == word);
        self.at += found as usize;
        found
    }

    fn word(&mut self) -> Result<String, String> {
        match self.peek() {
            Some(Token::Word(word)) => {
                let word = word.clone();
                self.at += 1;
                Ok(word)
            }
            _ => Err("expected a name".into()),
        }
    }

    fn int(&mut self) -> Result<u32, String> {
        match self.peek() {
            Some(&Token::Int(value)) => {
                self.at += 1;
                Ok(value)
            }
            _ => Err("expected an integer".into()),
        }
    }

    fn line(&mut self, inputs: &mut Inputs, open: &mut Vec<Parent>) -> Result<(), String> {
        for (words, is_global) in [
            (
                [
                    "type",
                    "entryPointSpecializationArg",
                    "entryPointExistentialType",
                ],
                false,
            ),
            (
                [
                    "global_type",
                    "globalSpecializationArg",
                    "globalExistentialType",
                ],
                true,
            ),
        ] {
            if words.iter().any(|word| self.eat_word(word)) {
                let name = self.type_name()?;
                let list = if is_global {
                    &mut inputs.global_types
                } else {
                    &mut inputs.entry_types
                };
                list.push(name);
                return Ok(());
            }
        }
        if self.eat_word("render_targets") {
            return self.int().map(drop);
        }
        if self.eat_word("end") {
            let parent = open.pop().ok_or("`end` without a beginning")?;
            parent.close(inputs, open);
            return Ok(());
        }
        if self.eat_word("type_conformance") {
            let derived = self.type_name()?;
            self.need(':')?;
            let base = self.type_name()?;
            let id = if self.eat('=') {
                Some(self.int()?)
            } else {
                None
            };
            inputs.conformances.push(Conformance { derived, base, id });
            return Ok(());
        }
        if self.eat_word("set") {
            let name = self.path()?;
            self.need('=')?;
            let input = self.expression()?;
            let name = Some(name);
            add(Field { name, input }, inputs, open);
            return Ok(());
        }
        let object = if self.eat_word("begin_array") {
            None
        } else if self.eat_word("begin_object") {
            let mut type_name = None;
            self.options(|reader, option| {
                if option != "type" {
                    return Ok(false);
                }
                reader.need('=')?;
                type_name = Some(reader.type_name()?);
                Ok(true)
            })?;
            Some(type_name)
        } else {
            let mut input = Input::new(self.simple_value()?);
            let (name, is_output) = self.bindings()?;
            input.is_output = is_output;
            add(Field { name, input }, inputs, open);
            return Ok(());
        };
        let (name, is_output) = self.bindings()?;
        open.push(Parent {
            name,
            is_output,
            object,
            children: Vec::new(),
        });
        Ok(())
    }

    /// Reads `: out, name=path`, where the commas and the `=` are optional.
    fn bindings(&mut self) -> Result<(Option<String>, bool), String> {
        let (mut name, mut is_output) = (None, false);
        if self.eat(':') {
            while self.peek().is_some() {
                if self.eat_word("out") {
                    is_output = true;
                } else if self.eat_word("name") {
                    self.eat('=');
                    name = Some(self.path()?);
                } else {
                    // Upstream prints a message and goes on.
                    break;
                }
                self.eat(',');
            }
        }
        Ok((name, is_output))
    }

    fn path(&mut self) -> Result<String, String> {
        let mut path = self.word()?;
        loop {
            if self.eat('[') {
                path += &format!("[{}]", self.int()?);
                self.need(']')?;
            } else if self.eat('.') {
                path += &format!(".{}", self.word()?);
            } else {
                return Ok(path);
            }
        }
    }

    fn type_name(&mut self) -> Result<String, String> {
        let mut name = self.word()?;
        while self.eat('.') {
            name += &format!(".{}", self.word()?);
        }
        if self.eat('<') {
            let mut arguments = Vec::new();
            loop {
                arguments.push(match self.int() {
                    Ok(value) => value.to_string(),
                    Err(_) => self.type_name()?,
                });
                if !self.eat(',') {
                    break;
                }
            }
            self.need('>')?;
            name += &format!("<{}>", arguments.join(","));
        }
        Ok(name)
    }

    fn expression(&mut self) -> Result<Input, String> {
        let negative = self.eat('-');
        let token = self.peek().cloned().ok_or("expected a value")?;
        self.at += 1;
        let value = match token {
            Token::Int(value) => Value::data(if negative {
                value.wrapping_neg()
            } else {
                value
            }),
            Token::Float(value) => Value::data(if negative { -value } else { value }.to_bits()),
            _ if negative => return Err("expected a number after `-`".into()),
            Token::Mark('{') => {
                let mut fields = Vec::new();
                while !self.eat('}') {
                    let is_named = matches!(self.peek(), Some(Token::Word(_)))
                        && self.tokens.get(self.at + 1) == Some(&Token::Mark(':'));
                    let mut name = None;
                    if is_named {
                        name = Some(self.word()?);
                        self.need(':')?;
                    }
                    let input = self.expression()?;
                    fields.push(Field { name, input });
                    if self.peek() != Some(&Token::Mark('}')) {
                        self.need(',')?;
                    }
                }
                Value::Aggregate(fields)
            }
            Token::Mark('[') => {
                let mut items = Vec::new();
                while !self.eat(']') {
                    items.push(self.expression()?);
                    if self.peek() != Some(&Token::Mark(']')) {
                        self.need(',')?;
                    }
                }
                Value::Array(items)
            }
            Token::Word(word) => match word.as_str() {
                "new" => {
                    let is_named = matches!(self.peek(), Some(Token::Word(_)));
                    let type_name = if is_named {
                        Some(self.type_name()?)
                    } else {
                        None
                    };
                    let content = Box::new(self.expression()?);
                    Value::Object { type_name, content }
                }
                "out" => {
                    let mut input = self.expression()?;
                    input.is_output = true;
                    return Ok(input);
                }
                "specialize" => {
                    let mut types = Vec::new();
                    self.need('(')?;
                    while !self.eat(')') {
                        types.push(self.type_name()?);
                        self.eat(',');
                    }
                    let content = Box::new(self.expression()?);
                    Value::Specialize { types, content }
                }
                "dynamic" => {
                    let types = vec!["__Dynamic".to_string()];
                    let content = Box::new(self.expression()?);
                    Value::Specialize { types, content }
                }
                _ => {
                    self.at -= 1;
                    self.simple_value()?
                }
            },
            token => return Err(format!("unexpected {token:?}")),
        };
        Ok(Input::new(value))
    }

    /// Reads a value that starts with the name of its kind.
    fn simple_value(&mut self) -> Result<Value, String> {
        let kind = self.word()?;
        match kind.as_str() {
            "uniform" | "cbuffer" => {
                let mut data = Data::default();
                self.options(|reader, option| reader.data_option(option, &mut data))?;
                Ok(match kind.as_str() {
                    "uniform" => Value::Data(data),
                    // Upstream treats it as an object that takes its content from raw data.
                    _ => Value::Object {
                        type_name: None,
                        content: Box::new(Input::new(Value::Data(data))),
                    },
                })
            }
            "ubuffer" | "RWTextureBuffer" => self.buffer().map(Value::Buffer),
            "AccelerationStructure" => Ok(Value::AccelerationStructure),
            "Sampler" => {
                let mut sampler = Sampler::default();
                self.options(|reader, option| reader.sampler_option(option, &mut sampler))?;
                Ok(Value::Sampler(sampler))
            }
            _ => {
                let (is_writable, name) = match kind.strip_prefix("RW") {
                    Some(name) => (true, name),
                    None => (false, kind.as_str()),
                };
                let shape = name.strip_prefix("Texture");
                let sampled = shape.and_then(|shape| shape.strip_prefix("Sampler"));
                let dimension = match sampled.or(shape) {
                    Some("1D") => 1,
                    Some("2D" | "Cube") => 2,
                    Some("3D") => 3,
                    _ => return Err(format!("unknown input type `{kind}`")),
                };
                let mut texture = Texture {
                    dimension,
                    is_cube: name.ends_with("Cube"),
                    is_writable,
                    is_depth: false,
                    array_length: 0,
                    size: 4,
                    mip_count: 0,
                    sample_count: 1,
                    format: "RGBA8Unorm".into(),
                    content: Content::One,
                };
                let mut sampler = Sampler::default();
                self.options(|reader, option| {
                    Ok(reader.texture_option(option, &mut texture)?
                        || (sampled.is_some() && reader.sampler_option(option, &mut sampler)?))
                })?;
                Ok(match sampled {
                    Some(_) => Value::TextureSampler(texture, sampler),
                    None => Value::Texture(texture),
                })
            }
        }
    }

    fn buffer(&mut self) -> Result<Buffer, String> {
        let mut buffer = Buffer {
            stride: 0,
            is_only_read: false,
            count: 1,
            counter: None,
            format: None,
            data: Data::default(),
        };
        self.options(|reader, option| {
            match option {
                "stride" => buffer.stride = reader.assigned_int()?,
                "count" => buffer.count = reader.assigned_int()?,
                "counter" => buffer.counter = Some(reader.assigned_int()? as u32),
                "format" => {
                    reader.need('=')?;
                    buffer.format = Some(reader.word()?);
                }
                "random" => return Err("random data is not supported".into()),
                _ => return reader.data_option(option, &mut buffer.data),
            }
            Ok(true)
        })?;
        Ok(buffer)
    }

    /// Reads `(option, option=value)` and gives each option name to `read`, which returns false for an unknown one.
    fn options(
        &mut self,
        mut read: impl FnMut(&mut Self, &str) -> Result<bool, String>,
    ) -> Result<(), String> {
        if !self.eat('(') {
            return Ok(());
        }
        while !self.eat(')') {
            let option = self.word()?;
            if !read(self, &option)? {
                return Err(format!("unknown option `{option}`"));
            }
            if !self.eat(',') {
                return self.need(')');
            }
        }
        Ok(())
    }

    fn assigned_int(&mut self) -> Result<usize, String> {
        self.need('=')?;
        self.int().map(|value| value as usize)
    }

    fn data_option(&mut self, option: &str, data: &mut Data) -> Result<bool, String> {
        if option != "data" {
            return Ok(false);
        }
        self.need('=')?;
        self.need('[')?;
        while !self.eat(']') {
            let negative = self.eat('-');
            let token = self.peek().cloned().ok_or("the data has no end")?;
            self.at += 1;
            let signed = |value: f32| if negative { -value } else { value };
            match token {
                Token::Int(value) => {
                    data.words.push(if negative {
                        value.wrapping_neg()
                    } else {
                        value
                    });
                }
                Token::Float(value) => data.words.push(signed(value).to_bits()),
                Token::Half(value) => data.words.push(half_bits(signed(value)) as u32),
                Token::Word(name) if !negative => {
                    data.addresses.push((data.words.len(), name));
                    data.words.extend([0, 0]);
                }
                Token::Mark(',') => {}
                token => return Err(format!("unexpected {token:?} in the data")),
            }
        }
        Ok(true)
    }

    fn sampler_option(&mut self, option: &str, sampler: &mut Sampler) -> Result<bool, String> {
        match option {
            "depthCompare" => sampler.compares = true,
            "filteringMode" => {
                self.need('=')?;
                sampler.is_point = self.word()? == "point";
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn texture_option(&mut self, option: &str, texture: &mut Texture) -> Result<bool, String> {
        match option {
            "depth" => texture.is_depth = true,
            "arrayLength" => texture.array_length = self.assigned_int()?,
            "size" => texture.size = self.assigned_int()?,
            "mipMaps" => texture.mip_count = self.assigned_int()?,
            "format" => {
                self.need('=')?;
                texture.format = self.word()?;
            }
            "content" => {
                self.need('=')?;
                texture.content = match self.word()?.as_str() {
                    "zero" => Content::Zero,
                    "one" => Content::One,
                    "chessboard" => Content::Chessboard,
                    _ => Content::Gradient,
                };
            }
            "sampleCount" => {
                self.need('=')?;
                const NAMES: [&str; 7] = [
                    "one",
                    "two",
                    "four",
                    "eight",
                    "sixteen",
                    "thirtyTwo",
                    "sixtyFour",
                ];
                let word = self.word()?;
                let power = NAMES.iter().position(|name| *name == word);
                texture.sample_count = 1 << power.ok_or("unknown sample count")?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

impl Value {
    fn data(word: u32) -> Self {
        Value::Data(Data {
            words: vec![word],
            addresses: Vec::new(),
        })
    }
}

/// Rounds to the nearest half, with ties to even.
pub fn half_bits(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = (bits >> 16 & 0x8000) as u16;
    let exponent = (bits >> 23 & 0xff) as i32;
    let fraction = bits & 0x7f_ffff;
    if exponent == 0xff {
        return sign | 0x7c00 | if fraction != 0 { 0x200 } else { 0 };
    }
    let exponent = exponent - 112;
    if exponent >= 31 {
        return sign | 0x7c00;
    }
    // A subnormal half has a hidden bit that moves into the fraction.
    let (mantissa, shift) = match exponent {
        1.. => ((exponent as u32) << 23 | fraction, 13),
        -10..=0 => (fraction | 0x80_0000, (14 - exponent) as u32),
        _ => return sign,
    };
    let rest = mantissa & ((1 << shift) - 1);
    let middle = 1 << (shift - 1);
    let kept = mantissa >> shift;
    sign | (kept + (rest > middle || (rest == middle && kept & 1 == 1)) as u32) as u16
}

pub fn half_value(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let fraction = (bits & 0x3ff) as f32;
    sign * match bits >> 10 & 31 {
        0 => fraction * 2f32.powi(-24),
        31 if fraction != 0.0 => f32::NAN,
        31 => f32::INFINITY,
        exponent => (1.0 + fraction / 1024.0) * 2f32.powi(exponent as i32 - 15),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn only(text: &str) -> Field {
        let mut inputs = parse(&format!("//TEST_INPUT: {text}")).unwrap();
        assert_eq!(inputs.fields.len(), 1);
        inputs.fields.remove(0)
    }

    #[test]
    fn reads_buffers_with_data() {
        let field = only(
            "ubuffer(data=[1 -2 0x10, 1.0 -0.5f 1.0h ptr], stride=4, count=9):out,name=b.c[2]",
        );
        assert_eq!(field.name.as_deref(), Some("b.c[2]"));
        assert!(field.input.is_output);
        let Value::Buffer(buffer) = field.input.value else {
            panic!("not a buffer");
        };
        assert_eq!((buffer.stride, buffer.count), (4, 9));
        let expected = [
            1,
            -2i32 as u32,
            16,
            1f32.to_bits(),
            (-0.5f32).to_bits(),
            0x3c00,
            0,
            0,
        ];
        assert_eq!(buffer.data.words, expected);
        assert_eq!(buffer.data.addresses, [(6, "ptr".to_string())]);
    }

    #[test]
    fn packs_small_elements_and_fills_the_rest() {
        let words = |text: &str| match only(text).input.value {
            Value::Buffer(buffer) => buffer.words(),
            _ => panic!("not a buffer"),
        };
        assert_eq!(
            words("ubuffer(data=[1 2 -1], stride=2)"),
            [0x2_0001, 0xffff]
        );
        assert_eq!(
            words("ubuffer(data=[1 2 3 4 5], stride=1)"),
            [0x0403_0201, 5]
        );
        assert_eq!(words("ubuffer(data=[9], stride=4, count=3)"), [9, 0, 0]);
    }

    #[test]
    fn knows_from_the_declaration_what_a_handle_lets_the_shader_do() {
        let is_only_read = |declaration: &str| {
            let source = format!("//TEST_INPUT:ubuffer(data=[1]):name=input\n{declaration}\n");
            match parse(&source).unwrap().fields.remove(0).input.value {
                Value::Buffer(buffer) => buffer.is_only_read,
                _ => panic!("not a buffer"),
            }
        };
        assert!(is_only_read(
            "uniform StructuredBuffer<float>.Handle input;"
        ));
        assert!(is_only_read("DescriptorHandle<ByteAddressBuffer> input ;"));
        assert!(!is_only_read(
            "uniform RWStructuredBuffer<float>.Handle input;"
        ));
        // These are no handles, or have another name.
        assert!(!is_only_read("StructuredBuffer<float> input;"));
        assert!(!is_only_read(
            "uniform StructuredBuffer<float>.Handle second_input;"
        ));
    }

    #[test]
    fn reads_nested_values() {
        let field =
            only("set gObj = new Outer<int, S.T<3>>{ a: 1, [2.0, 3], out ubuffer(stride=4) }");
        let Value::Object { type_name, content } = field.input.value else {
            panic!("not an object");
        };
        assert_eq!(type_name.as_deref(), Some("Outer<int,S.T<3>>"));
        let Value::Aggregate(fields) = content.value else {
            panic!("not an aggregate");
        };
        assert_eq!(fields[0].name.as_deref(), Some("a"));
        assert!(matches!(&fields[1].input.value, Value::Array(items) if items.len() == 2));
        assert!(fields[2].input.is_output);
    }

    #[test]
    fn closes_blocks_in_order() {
        let text = "//TEST_INPUT:begin_object(type=A):name=x\n//TEST_INPUT:uniform(data=[1]):name=y\n//TEST_INPUT:end\n//TEST_INPUT:Sampler:name=s";
        let inputs = parse(text).unwrap();
        let names: Vec<_> = inputs
            .fields
            .iter()
            .map(|field| field.name.as_deref())
            .collect();
        assert_eq!(names, [Some("x"), Some("s")]);
        assert!(parse("//TEST_INPUT:end").is_err());
    }

    #[test]
    fn reads_types_and_conformances() {
        let text = "//TEST_INPUT:type A.B\n//TEST_INPUT: type_conformance Impl<int>:IFoo = 3;\n//TEST_INPUT:global_type G";
        let inputs = parse(text).unwrap();
        assert_eq!(inputs.entry_types, ["A.B"]);
        assert_eq!(inputs.global_types, ["G"]);
        assert_eq!(inputs.conformances[0].derived, "Impl<int>");
        assert_eq!(inputs.conformances[0].id, Some(3));
    }

    #[test]
    fn reads_textures() {
        let field =
            only("TextureSamplerCube(size=8, content = gradient, depthCompare, mipMaps=1):name t");
        let Value::TextureSampler(texture, sampler) = field.input.value else {
            panic!("not a texture");
        };
        assert!(texture.is_cube && sampler.compares);
        assert_eq!((texture.size, texture.mip_count), (8, 1));
        assert_eq!(texture.content, Content::Gradient);
        assert!(parse("//TEST_INPUT:Texture4D").is_err());
    }

    #[test]
    fn converts_halves() {
        for (value, bits) in [
            (1.0, 0x3c00),
            (-2.0, 0xc000),
            (0.0, 0),
            (65504.0, 0x7bff),
            (1e6, 0x7c00),
        ] {
            assert_eq!(half_bits(value), bits);
        }
        for bits in (0..=0x7c00).chain(0x8000..=0xfc00) {
            assert_eq!(half_bits(half_value(bits)), bits);
        }
        assert_eq!(
            half_bits(1.0 + 1.0 / 2048.0),
            0x3c00,
            "a tie rounds to even"
        );
    }
}
