//! Macros and their expansion.

use crate::preprocess::{MAX_DEPTH, MAX_MADE, Preprocessor, TEXT_OF_ONE};
use crate::token::{Kind, Token, flags};
use crate::{Context, codes, lex};
use slag_base::{Diag, List, Loc, Name, Severity, Span, Stop, Text, id, text};

id!(MacroId);

pub(crate) struct Macro {
    pub name: Span,
    pub kind: MacroKind,
    pub body: List<Token>,
    pub parts: List<Part>,
}

impl Macro {
    pub fn bytes(&self) -> usize {
        let Macro {
            name: _,
            kind,
            body,
            parts,
        } = self;
        let params = match kind {
            MacroKind::Function(params) => params.bytes(),
            MacroKind::Object | MacroKind::Line | MacroKind::File => 0,
        };
        body.bytes() + parts.bytes() + params
    }
}

pub(crate) enum MacroKind {
    Object,
    Function(List<Param>),
    /// `__LINE__`
    Line,
    /// `__FILE__`
    File,
}

pub(crate) struct Param {
    pub name: Name,
    pub span: Span,
    pub variadic: bool,
    /// The body uses the argument with its macros expanded.
    pub expanded: bool,
}

/// A piece of the body of a macro. The numbers are indices of tokens of the body and of parameters.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Tokens(u32, u32),
    Argument {
        param: u32,
        expand: bool,
    },
    /// `#param`
    Text {
        at: u32,
        param: u32,
    },
    /// `##`
    Paste(u32),
}

impl Macro {
    /// Takes a body apart and reports wrong uses of `#` and `##`.
    pub(crate) fn new(name: Span, kind: MacroKind, body: List<Token>, cx: &mut Context) -> Macro {
        let mut m = Macro {
            name,
            kind,
            body,
            parts: List::new(),
        };
        let mut start = 0;
        let mut i = 0;
        while let Some(t) = m.body.get(i).copied() {
            let at = i;
            i += 1;
            let part = match t.kind {
                Kind::Ident => match m.param(t.text) {
                    Some(param) => Part::Argument {
                        param,
                        expand: true,
                    },
                    None => continue,
                },
                Kind::Hash => {
                    let next = m.body.get(i).filter(|n| n.kind == Kind::Ident);
                    let Some(param) = next.and_then(|n| m.param(n.text)) else {
                        let d = Diag::error(
                            15407,
                            t.span(),
                            "'#' must stand before a parameter of the macro",
                        )
                        .help("write '##' to join two tokens");
                        cx.diags.push(d);
                        continue;
                    };
                    i += 1;
                    Part::Text {
                        at: at as u32,
                        param,
                    }
                }
                Kind::HashHash if at == 0 || i == m.body.len() => {
                    let (code, place) = match at {
                        0 => (15405, "before"),
                        _ => (15406, "after"),
                    };
                    let d = Diag::error(
                        code,
                        t.span(),
                        text!("'##' joins two tokens, but there is none {place} it"),
                    )
                    .here("remove this")
                    .fix(t.span(), "");
                    cx.diags.push(d);
                    continue;
                }
                Kind::HashHash => Part::Paste(at as u32),
                _ => continue,
            };
            if at > start {
                m.parts.push(Part::Tokens(start as u32, at as u32));
            }
            // Joining is the same however often it is asked for.
            if !(matches!(part, Part::Paste(_)) && matches!(m.parts.last(), Some(Part::Paste(_)))) {
                m.parts.push(part);
            }
            start = i;
        }
        if m.body.len() > start {
            m.parts
                .push(Part::Tokens(start as u32, m.body.len() as u32));
        }
        // An argument next to `##` is used as it was written.
        for i in 0..m.parts.len() {
            let joins = |p: Option<&Part>| matches!(p, Some(Part::Paste(_)));
            let joined = joins(m.parts.get(i + 1)) || i > 0 && joins(m.parts.get(i - 1));
            if let Part::Argument { param, expand } = &mut m.parts[i] {
                *expand = !joined;
                if let (MacroKind::Function(params), false) = (&mut m.kind, joined) {
                    params[*param as usize].expanded = true;
                }
            }
        }
        m
    }
    fn param(&self, name: Name) -> Option<u32> {
        match &self.kind {
            MacroKind::Function(params) => {
                params.iter().position(|p| p.name == name).map(|i| i as u32)
            }
            _ => None,
        }
    }
    /// The text from the first token of the body to the last.
    fn body_span(&self) -> Span {
        match (self.body.first(), self.body.last()) {
            (Some(a), Some(b)) => a.span().to(b.span()),
            _ => Span::NONE,
        }
    }
}

/// Which macros are being expanded.
///
/// None of them is expanded again inside of its own expansion. That includes the arguments of the calls that come from it.
#[derive(Default)]
pub(crate) struct Busy {
    /// How often everything has ended.
    over: u32,
    /// For each macro that is being expanded, a number above `over`.
    begun: List<u32>,
}

impl Busy {
    fn contains(&self, id: MacroId) -> bool {
        self.begun
            .get(id.0 as usize)
            .is_some_and(|&n| n > self.over)
    }
    fn begin(&mut self, id: MacroId) {
        let i = id.0 as usize;
        if i >= self.begun.len() {
            self.begun.resize(i + 1, 0);
        }
        self.begun[i] = self.over + 1;
    }
    fn end(&mut self, id: MacroId) {
        self.begun[id.0 as usize] = 0;
    }
    /// Ends everything. Nobody reads a condition to its end when something is wrong with it.
    pub(crate) fn clear(&mut self) {
        self.over += 1;
    }
}

/// Tokens on their way through the expansion.
///
/// The result of an expansion is read again, together with what follows it, so it is put in front of the rest.
pub(crate) struct Stream {
    /// After the last frame, reading goes on in the current file.
    file: bool,
    frames: List<Frame>,
    /// The macros whose expansions have ended behind the last token.
    ended: List<MacroId>,
    /// A token that has been read and that no macro will replace.
    head: Option<Token>,
    /// The last token was not the result of an expansion in this stream.
    plain: bool,
    /// The outermost call, which `__LINE__` is about. An argument belongs to the call that it is a part of.
    call: Option<Span>,
    nested: bool,
    /// The comma or parenthesis behind the argument whose tokens these are.
    end: Option<Span>,
}

struct Frame {
    tokens: List<Token>,
    at: usize,
    /// The macro that the tokens come from.
    from: Option<MacroId>,
}

impl Stream {
    pub(crate) fn of_file() -> Stream {
        Stream {
            file: true,
            frames: List::new(),
            ended: List::new(),
            head: None,
            plain: true,
            call: None,
            nested: false,
            end: None,
        }
    }
    pub(crate) fn of_list(tokens: List<Token>) -> Stream {
        let mut s = Stream::of_file();
        s.file = false;
        s.push(tokens, None);
        s
    }
    fn push(&mut self, tokens: List<Token>, from: Option<MacroId>) {
        self.frames.push(Frame {
            tokens,
            at: 0,
            from,
        });
    }
    /// Puts the expansion of a macro in front of the rest.
    fn begin(&mut self, id: MacroId, tokens: List<Token>, busy: &mut Busy) {
        busy.begin(id);
        self.push(tokens, Some(id));
    }
    fn drop_empty(&mut self, busy: &mut Busy) {
        while self.frames.last().is_some_and(|f| f.at == f.tokens.len()) {
            if let Some(id) = self.frames.pop().and_then(|f| f.from) {
                busy.end(id);
                self.ended.push(id);
            }
        }
    }
    /// Says whether nothing is left in front of the file.
    pub(crate) fn is_clear(&mut self, busy: &mut Busy) -> bool {
        self.drop_empty(busy);
        self.frames.is_empty() && self.head.is_none()
    }
}

/// The arguments of one call.
struct Arguments {
    tokens: List<Token>,
    /// Where each argument starts and ends in `tokens`. The commas between them are in `tokens` too.
    ranges: List<(usize, usize)>,
    open: Span,
    close: Option<Token>,
}

impl Arguments {
    /// What stands behind an argument.
    fn end(&self, i: usize, variadic: bool) -> Option<Span> {
        let comma = self.ranges.get(i).filter(|_| !variadic);
        let comma = comma.and_then(|&(_, end)| self.tokens.get(end));
        comma.or(self.close.as_ref()).map(|t| t.span())
    }
    fn get(&self, i: usize, variadic: bool) -> &[Token] {
        let Some(&(start, end)) = self.ranges.get(i) else {
            return &[];
        };
        let end = match self.ranges.last() {
            Some(&(_, last)) if variadic => last,
            _ => end,
        };
        &self.tokens[start..end]
    }
}

impl Preprocessor<'_, '_> {
    fn read(&mut self, s: &mut Stream) -> Option<Token> {
        s.drop_empty(&mut self.busy);
        let count = s.frames.len();
        if let Some(f) = s.frames.last_mut() {
            let t = f.tokens[f.at];
            f.at += 1;
            s.ended.clear();
            s.plain = !s.file && count == 1;
            return Some(t);
        }
        if !s.file {
            return None;
        }
        let file = self.unit.stack.last_mut()?;
        let t = file.tokens.as_slice()[file.at];
        if t.kind == Kind::End {
            return None;
        }
        file.at += 1;
        s.ended.clear();
        s.plain = true;
        Some(t)
    }
    /// The next token as it was written.
    pub(crate) fn next_raw(&mut self, s: &mut Stream) -> Option<Token> {
        match s.head.take() {
            Some(t) => Some(t),
            None => self.read(s),
        }
    }
    pub(crate) fn peek_raw(&mut self, s: &mut Stream) -> Option<Token> {
        if s.head.is_some() || !s.is_clear(&mut self.busy) {
            return s.head.or_else(|| s.frames.last().map(|f| f.tokens[f.at]));
        }
        let file = self.unit.stack.last().filter(|_| s.file)?;
        let t = file.tokens.as_slice()[file.at];
        (t.kind != Kind::End).then_some(t)
    }
    /// The next token after all expansions.
    pub(crate) fn next(&mut self, s: &mut Stream) -> Result<Option<Token>, Stop> {
        self.peek(s)?;
        Ok(s.head.take())
    }
    pub(crate) fn peek(&mut self, s: &mut Stream) -> Result<Option<Token>, Stop> {
        while s.head.is_none() {
            let Some(t) = self.read(s) else {
                return Ok(None);
            };
            self.expand(s, t)?;
        }
        Ok(s.head)
    }
    /// Takes one token. The result is `None` when it was a macro, whose expansion comes next.
    pub(crate) fn step(&mut self, s: &mut Stream) -> Result<Option<Token>, Stop> {
        if s.head.is_none()
            && let Some(t) = self.read(s)
        {
            self.expand(s, t)?;
        }
        Ok(s.head.take())
    }
    fn expand(&mut self, s: &mut Stream, t: Token) -> Result<(), Stop> {
        match self.find(&t) {
            Some(id) => self.call(s, t, id)?,
            None => s.head = Some(t),
        }
        Ok(())
    }
    /// The macro that a token calls.
    pub(crate) fn find(&mut self, t: &Token) -> Option<MacroId> {
        if t.kind != Kind::Ident || t.flags & flags::NO_EXPAND != 0 || self.unit.gave_up {
            return None;
        }
        self.unit.macros.find(t.text)
    }

    fn call(&mut self, s: &mut Stream, mut t: Token, id: MacroId) -> Result<(), Stop> {
        if self.busy.contains(id) {
            t.flags |= flags::NO_EXPAND;
            s.head = Some(t);
            return Ok(());
        }
        if s.plain && !s.nested {
            s.call = Some(t.span());
        }
        let outermost = s.call.unwrap_or(t.span());
        let mut span = t.span();
        let mut arguments = None;
        if let MacroKind::Function(_) = self.unit.macros.get(id).kind {
            if self.peek_raw(s).is_none_or(|n| n.kind != Kind::LParen) {
                s.head = Some(t);
                return Ok(());
            }
            let args = self.arguments(s, &t, id);
            if !self.counts_agree(&args, &t, id) {
                // The parser knows that such a token has been reported, so nothing follows from this one mistake.
                t.kind = Kind::Invalid;
                s.head = Some(t);
                return Ok(());
            }
            if let Some(last) = args.close.or(args.tokens.last().copied()) {
                let sources = &self.cx.sources;
                if last.loc > t.loc && sources.find(last.loc) == sources.find(t.loc) {
                    span = span.to(last.span());
                }
            }
            arguments = Some(args);
        }
        let mut expanded: List<List<Token>> = List::new();
        if let Some(args) = &arguments {
            for i in 0.. {
                let MacroKind::Function(params) = &self.unit.macros.get(id).kind else {
                    break;
                };
                let Some(p) = params.get(i) else { break };
                let tokens = match p.expanded {
                    true => args.get(i, p.variadic),
                    false => &[],
                };
                expanded.push(self.argument(tokens, outermost, args.end(i, p.variadic))?);
            }
        }
        if self.unit.gave_up {
            // An argument is nested too deeply, and that has been reported.
            // Without this, every level around it would copy what is left of it once more.
            t.kind = Kind::Invalid;
            s.head = Some(t);
            return Ok(());
        }
        let has_room = self.unit.made <= MAX_MADE && !self.cx.sources.is_full();
        let m = self.unit.macros.get(id);
        let tokens = match m.kind {
            _ if !has_room => None,
            MacroKind::Line | MacroKind::File => {
                let place = self.cx.sources.place(outermost.start);
                let (path, line) = place.map_or(("", 0), |p| self.cx.sources.shown(&p));
                let (kind, spelling) = match m.kind {
                    MacroKind::Line => (Kind::Int, text!("{line}")),
                    _ => (Kind::Str, quote(path)),
                };
                self.unit.made += 1;
                Some(slag_base::list![made(kind, spelling, span, span, self.cx)])
            }
            _ => {
                let count = &mut self.unit.made;
                substitute(m, arguments.as_ref(), &expanded, span, count, self.cx)
            }
        };
        let Some(mut tokens) = tokens else {
            if !self.unit.has_enough {
                self.unit.has_enough = true;
                let d = Diag::new(
                    Severity::Error,
                    codes::TOO_MANY,
                    outermost,
                    "this macro makes too many tokens",
                )
                .help(text!("a file may have {MAX_MADE} tokens from macros, each with up to {TEXT_OF_ONE} bytes of text; a macro that uses another one twice doubles them"));
                self.cx.diags.push(d);
            }
            t.kind = Kind::Invalid;
            s.head = Some(t);
            return Ok(());
        };
        if let Some(first) = tokens.first_mut() {
            first.flags |= t.flags & (flags::LINE_START | flags::SPACE);
        }
        if arguments.is_some_and(|a| a.close.is_none()) {
            if let Some(last) = tokens.last_mut() {
                last.flags |= flags::CUT_OFF;
            }
            // Nothing stands behind such a call, but it is still inside of the expansions with its last token.
            for id in core::mem::take(&mut s.ended).into_iter().rev() {
                s.begin(id, List::new(), &mut self.busy);
            }
        }
        self.cx.meter.work(tokens.len() + 1);
        self.check()?;
        s.begin(id, tokens, &mut self.busy);
        Ok(())
    }

    /// Reads the arguments of a call. The next token is the opening parenthesis.
    fn arguments(&mut self, s: &mut Stream, name: &Token, id: MacroId) -> Arguments {
        let open = self.read(s).map_or(name.span(), |t| t.span());
        let mut a = Arguments {
            tokens: List::new(),
            ranges: List::new(),
            open,
            close: None,
        };
        let (mut start, mut depth) = (0, 0usize);
        while let Some(mut t) = self.read(s) {
            match t.kind {
                Kind::LParen => depth += 1,
                Kind::RParen if depth == 0 => {
                    a.close = Some(t);
                    break;
                }
                Kind::RParen => depth -= 1,
                Kind::Comma if depth == 0 => {
                    a.ranges.push((start, a.tokens.len()));
                    start = a.tokens.len() + 1;
                }
                Kind::Ident => {
                    // The argument is expanded later, when it is no longer known where it came from.
                    if let Some(id) = self.find(&t)
                        && self.busy.contains(id)
                    {
                        t.flags |= flags::NO_EXPAND;
                    }
                }
                _ => {}
            }
            a.tokens.push(t);
        }
        if a.close.is_none() {
            // An argument of another macro ends with that argument, and nobody knows where the file goes on.
            let file = self.unit.stack.last().filter(|_| s.file);
            let end = file.and_then(|f| f.tokens.as_slice().get(f.at));
            let end = end.map_or(open, |t| Span::at(t.loc, 0));
            let d = Diag::warning(
                15500,
                open,
                text!(
                    "the call of the macro '{}' is never closed",
                    self.cx.names.get(name.text)
                ),
            )
            .here("this parenthesis has no partner")
            .token(end)
            .help("add ')' at the end of the arguments");
            let d = match s.end {
                Some(end) => d.label(end, "the argument with the call ends here"),
                None => d,
            };
            self.cx.diags.push(d);
        }
        // `F()` passes one empty argument to a macro with one parameter, and none to others.
        let one = match &self.unit.macros.get(id).kind {
            MacroKind::Function(p) => p.len() == 1 && !p[0].variadic,
            _ => false,
        };
        if one || !a.tokens.is_empty() {
            a.ranges.push((start, a.tokens.len()));
        }
        a
    }

    fn counts_agree(&mut self, args: &Arguments, name: &Token, id: MacroId) -> bool {
        let m = self.unit.macros.get(id);
        let MacroKind::Function(params) = &m.kind else {
            return true;
        };
        let variadic = params.last().is_some_and(|p| p.variadic);
        let (want, got) = (params.len() - variadic as usize, args.ranges.len());
        if got == want || variadic && got > want {
            return true;
        }
        let end = args.close.map_or(args.open, |c| c.span());
        let same = self.cx.sources.find(args.open.start) == self.cx.sources.find(end.start);
        let least = if variadic { "at least " } else { "" };
        let plural = if want == 1 { "" } else { "s" };
        let d = Diag::error(
            15501,
            if same { args.open.to(end) } else { args.open },
            text!(
                "the macro '{}' takes {least}{want} argument{plural}, but this call has {got}",
                self.cx.names.get(name.text)
            ),
        )
        .token(args.open)
        .note(m.name, "the macro is defined here");
        self.cx.diags.push(d);
        false
    }

    /// Expands an argument by itself, as if nothing stood behind it.
    fn argument(
        &mut self,
        tokens: &[Token],
        call: Span,
        end: Option<Span>,
    ) -> Result<List<Token>, Stop> {
        let list = List::from(tokens);
        if !tokens.iter().any(|t| self.find(t).is_some()) {
            return Ok(list);
        }
        if self.depth == MAX_DEPTH {
            // Going on would repeat the same nesting at every level, so no macro is expanded from here on.
            self.unit.gave_up = true;
            let d = Diag::new(
                Severity::Error,
                codes::TOO_DEEP,
                call,
                "the calls of macros in this call are nested too deeply",
            )
            .help(text!("use at most {MAX_DEPTH} calls inside each other"));
            self.cx.diags.push(d);
            return Ok(list);
        }
        self.depth += 1;
        let mut s = Stream::of_list(list);
        s.call = Some(call);
        s.nested = true;
        s.end = end;
        let mut out = List::new();
        while let Some(t) = self.next(&mut s)? {
            out.push(t);
        }
        self.depth -= 1;
        Ok(out)
    }
}

/// Copies the body of a macro and puts the arguments in.
///
/// `count` has all tokens from macros so far. There is no result when it becomes too high.
fn substitute(
    m: &Macro,
    args: Option<&Arguments>,
    expanded: &[List<Token>],
    call: Span,
    count: &mut usize,
    cx: &mut Context,
) -> Option<List<Token>> {
    let mut out: List<Token> = List::with_capacity(m.body.len());
    let body = m.body_span();
    let mut base = Loc::NONE;
    // How many of the last tokens belong to the part before, which is the left operand of a `##`.
    let mut last = 0;
    let mut paste = None;
    for part in &m.parts {
        let before = out.len();
        let argument = |param: u32| {
            let variadic = matches!(&m.kind, MacroKind::Function(p) if p[param as usize].variadic);
            args.map_or(&[][..], |a| a.get(param as usize, variadic))
        };
        // This has to be known before anything is copied, because a single call could fill all memory.
        *count += match *part {
            Part::Tokens(start, end) => (end - start) as usize,
            Part::Argument {
                param,
                expand: true,
            } => expanded[param as usize].len(),
            Part::Argument { param, .. } => argument(param).len(),
            Part::Text { param, .. } => {
                let texts = argument(param).iter().map(|t| spelling(t, cx).len() + 1);
                1 + texts.sum::<usize>() / TEXT_OF_ONE
            }
            Part::Paste(_) => 0,
        };
        if *count > MAX_MADE {
            return None;
        }
        match *part {
            Part::Tokens(start, end) => {
                if base.is_unknown() {
                    let len = (body.end.0 - body.start.0) as usize;
                    base = cx.sources.add_macro(call, body.start, len);
                }
                for t in &m.body[start as usize..end as usize] {
                    let mut t = *t;
                    t.loc = base.offset((t.loc.0 - body.start.0) as usize);
                    out.push(t);
                }
            }
            Part::Argument {
                param,
                expand: true,
            } => out.extend_from_slice(&expanded[param as usize]),
            Part::Argument { param, .. } => out.extend_from_slice(argument(param)),
            Part::Text { at, param } => {
                let text = stringize(argument(param), cx);
                let mut t = made(Kind::Str, text, call, m.body[at as usize].span(), cx);
                t.flags = m.body[at as usize].flags;
                out.push(t);
            }
            Part::Paste(at) => {
                paste = Some(m.body[at as usize].span());
                continue;
            }
        }
        let mut start = before;
        if let Some(sign) = paste.take() {
            start -= last.min(1);
            if let Some(text) = join(&mut out, start, before, sign, call, cx) {
                // It is one token instead of two.
                *count = *count - 1 + text / TEXT_OF_ONE;
            }
        }
        last = out.len() - start;
    }
    (*count <= MAX_MADE).then_some(out)
}

/// Joins the tokens before and after `middle`, and gives the length of their text. When one of them is missing, the other stays as it is.
///
/// The left one is at `start`, or missing if that is `middle`.
fn join(
    out: &mut List<Token>,
    start: usize,
    middle: usize,
    sign: Span,
    call: Span,
    cx: &mut Context,
) -> Option<usize> {
    if start == middle || middle == out.len() {
        return None;
    }
    let left = out[start];
    let joined = text!("{}{}", spelling(&left, cx), spelling(&out[middle], cx));
    let len = joined.len();
    let whole = Span::at(cx.sources.add_made(call, sign, joined), len);
    let lexed = lex::read(cx.sources.find(whole.start)?, cx);
    for (_, d) in lexed.problems {
        cx.diags.push(d);
    }
    let tokens = lexed.tokens.as_slice();
    let tokens = &tokens[..tokens.len() - 1];
    if tokens.len() != 1 {
        let d = Diag::warning(
            15503,
            whole,
            text!(
                "'##' has joined '{}', which is not one token",
                cx.sources.text(whole)
            ),
        )
        .help("remove the '##', because the tokens stay separate anyway");
        cx.diags.push(d);
    }
    let rest = out.split_off(middle + 1);
    out.truncate(start);
    out.extend_from_slice(tokens);
    if let Some(t) = out.get_mut(start) {
        t.flags = left.flags & !flags::NO_EXPAND;
    }
    out.extend_from_slice(&rest);
    Some(len)
}

pub(crate) fn spelling<'a>(t: &Token, cx: &'a Context) -> &'a str {
    match t.text.is_none() {
        true => t.kind.text(),
        false => cx.names.get(t.text),
    }
}

/// A token whose text appears nowhere in the source.
fn made(kind: Kind, text: Text, call: Span, from: Span, cx: &mut Context) -> Token {
    let name = cx.names.add(&text);
    let len = text.len().min(u16::MAX as usize) as u16;
    Token {
        kind,
        flags: 0,
        len,
        text: name,
        loc: cx.sources.add_made(call, from, text),
    }
}

/// Tokens as text, with one space where there was any.
pub(crate) fn plain_text(tokens: &[Token], cx: &Context) -> Text {
    let mut out = Text::new();
    for (i, t) in tokens.iter().enumerate() {
        if i > 0 && t.flags & flags::SPACE != 0 {
            out.push(' ');
        }
        out.push_str(spelling(t, cx));
    }
    out
}

fn stringize(tokens: &[Token], cx: &Context) -> Text {
    quote(&plain_text(tokens, cx))
}

/// Writes text as a string literal.
fn quote(s: &str) -> Text {
    let mut out = Text::from("\"");
    for c in s.chars() {
        let escaped = match c {
            '\x07' => 'a',
            '\x08' => 'b',
            '\x0c' => 'f',
            '\n' => 'n',
            '\r' => 'r',
            '\t' => 't',
            '\x0b' => 'v',
            '\'' | '"' | '\\' => c,
            _ => {
                out.push(c);
                continue;
            }
        };
        out.push('\\');
        out.push(escaped);
    }
    out.push('"');
    out
}
