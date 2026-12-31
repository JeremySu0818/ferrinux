// SPDX-License-Identifier: GPL-2.0-only
//! The pinned `lib/cmdline.c` `next_arg` tokenizer and `parameq` name
//! comparison.  Spans refer to the original command-line buffer; outer quotes
//! are excluded exactly where the C parser terminates them.

#![no_std]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    fn slice<'a>(&self, buf: &'a [u8]) -> &'a [u8] {
        &buf[self.start..self.end]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arg {
    pub param: Span,
    /// `None` is a bare parameter; `Some` includes an empty value for `name=`.
    pub value: Option<Span>,
}

pub struct NextArg<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> NextArg<'a> {
    pub const fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub fn param(&self, arg: &Arg) -> &'a [u8] {
        arg.param.slice(self.buf)
    }

    pub fn value(&self, arg: &Arg) -> Option<&'a [u8]> {
        arg.value.map(|span| span.slice(self.buf))
    }

    /// Remaining input after the most recently returned token.  Whitespace
    /// beyond the single consumed separator is left for the next `NextArg`.
    pub fn remaining(&self) -> &'a [u8] {
        &self.buf[self.pos..]
    }

    /// Find the first matching parameter using `parse_args` name and
    /// delimiter rules.  A bare `--` ends the kernel-option stream.
    pub fn find_param(&mut self, name: &[u8]) -> Option<Arg> {
        while let Some(arg) = self.next_arg() {
            if arg.value.is_none() && self.param(&arg) == b"--" {
                return None;
            }
            if parameq(self.param(&arg), name) {
                return Some(arg);
            }
        }
        None
    }

    /// Mirror `next_arg`: quotes group whitespace, the first non-zero `=`
    /// splits the parameter, and outer value/token quotes are excluded.
    pub fn next_arg(&mut self) -> Option<Arg> {
        while self.pos < self.buf.len() && is_space(self.buf[self.pos]) {
            self.pos += 1;
        }
        if self.pos >= self.buf.len() {
            return None;
        }

        let mut start = self.pos;
        let mut quoted = false;
        let mut in_quote = false;
        if self.buf[start] == b'"' {
            start += 1;
            quoted = true;
            in_quote = true;
        }

        let mut i = 0usize;
        let mut equals = 0usize;
        while start + i < self.buf.len() {
            let c = self.buf[start + i];
            if is_space(c) && !in_quote {
                break;
            }
            if equals == 0 && c == b'=' {
                equals = i;
            }
            if c == b'"' {
                in_quote = !in_quote;
            }
            i += 1;
        }

        let value_quote = equals != 0 && equals + 1 < i && self.buf[start + equals + 1] == b'"';
        let mut end = i;
        if i > 0 && (quoted || value_quote) && self.buf[start + i - 1] == b'"' {
            end = i - 1;
        }

        let param_end = if equals == 0 { end } else { equals };
        let value = if equals == 0 {
            None
        } else {
            let mut value_start = equals + 1;
            if value_start < i && self.buf[start + value_start] == b'"' {
                value_start += 1;
            }
            let value_start = (start + value_start).min(self.buf.len());
            let value_end = (start + end).max(value_start).min(self.buf.len());
            Some(Span {
                start: value_start,
                end: value_end,
            })
        };
        let arg = Arg {
            param: Span {
                start,
                end: start + param_end,
            },
            value,
        };

        self.pos = if start + i < self.buf.len() {
            start + i + 1
        } else {
            start + i
        };
        Some(arg)
    }
}

fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// `parameq`: exact names with `-` normalized to `_` on both sides.
pub fn parameq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b.iter()).all(|(a, b)| {
            (if *a == b'-' { b'_' } else { *a }) == (if *b == b'-' { b'_' } else { *b })
        })
}
