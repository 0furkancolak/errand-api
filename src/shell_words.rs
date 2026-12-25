//! The part of the shell's quoting rules that copied curl commands use.

use std::iter::Peekable;
use std::str::Chars;

use anyhow::{Context, Result, bail};

use crate::template;

/// Characters that are safe to leave unquoted in every common shell.
const PLAIN: &str = "-_./:=@%+,";

/// Splits a command into words. `$NAME` becomes `{{NAME}}`, so a secret stays out of the result.
pub fn split(command: &str) -> Result<Vec<String>> {
    let mut words = Vec::new();
    let mut characters = command.chars().peekable();
    while let Some(word) = next_word(&mut characters)? {
        words.push(String::from_utf8(word).ok().context("the command is not valid UTF-8 text")?);
    }
    Ok(words)
}

pub fn quote(word: &str) -> String {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || PLAIN.contains(c);
    if !word.is_empty() && word.chars().all(is_plain) {
        return word.to_owned();
    }
    format!("'{}'", word.replace('\'', r"'\''"))
}

fn next_word(characters: &mut Peekable<Chars>) -> Result<Option<Vec<u8>>> {
    let mut word: Option<Vec<u8>> = None;
    while let Some(character) = characters.next() {
        if character.is_whitespace() {
            if word.is_some() {
                break;
            }
            continue;
        }
        if character == '\\' && skip_line_end(characters) {
            continue;
        }
        let word = word.get_or_insert_default();
        match character {
            '\'' => read_single_quoted(characters, word)?,
            '"' => read_double_quoted(characters, word)?,
            '\\' => push(word, characters.next().context("the command ends with `\\`")?),
            '$' if characters.next_if_eq(&'\'').is_some() => read_ansi_quoted(characters, word)?,
            '$' => read_variable(characters, word)?,
            '|' | ';' | '&' | '<' | '>' | '(' | ')' | '`' => {
                bail!("`{character}` is not supported; paste a single curl command");
            }
            other => push(word, other),
        }
    }
    Ok(word)
}

fn push(word: &mut Vec<u8>, character: char) {
    word.extend(character.encode_utf8(&mut [0; 4]).bytes());
}

fn skip_line_end(characters: &mut Peekable<Chars>) -> bool {
    let carriage_return = characters.next_if_eq(&'\r').is_some();
    characters.next_if_eq(&'\n').is_some() || carriage_return
}

fn read_single_quoted(characters: &mut Peekable<Chars>, word: &mut Vec<u8>) -> Result<()> {
    loop {
        match characters.next().context("a `'` is never closed")? {
            '\'' => return Ok(()),
            other => push(word, other),
        }
    }
}

fn read_double_quoted(characters: &mut Peekable<Chars>, word: &mut Vec<u8>) -> Result<()> {
    loop {
        match characters.next().context("a `\"` is never closed")? {
            '"' => return Ok(()),
            '`' => bail!("a command inside the command is not supported"),
            '$' => read_variable(characters, word)?,
            '\\' if skip_line_end(characters) => {}
            '\\' => {
                // Inside double quotes the shell keeps the backslash before any other character.
                match characters.next_if(|c| matches!(c, '"' | '\\' | '$' | '`')) {
                    Some(escaped) => push(word, escaped),
                    None => push(word, '\\'),
                }
            }
            other => push(word, other),
        }
    }
}

fn read_variable(characters: &mut Peekable<Chars>, word: &mut Vec<u8>) -> Result<()> {
    let in_braces = characters.next_if_eq(&'{').is_some();
    let mut name = String::new();
    while let Some(character) = characters.next_if(|c| c.is_ascii_alphanumeric() || *c == '_') {
        name.push(character);
    }
    if in_braces && characters.next() != Some('}') {
        bail!("only `$NAME` and `${{NAME}}` are supported after `$`");
    }
    match characters.peek() {
        Some('(') if name.is_empty() => bail!("a command inside the command is not supported"),
        // The shell leaves a lone `$` as it is.
        _ if name.is_empty() && !in_braces => push(word, '$'),
        _ if template::is_variable_name(&name) => word.extend(template::variable(&name).bytes()),
        _ => bail!("only `$NAME` and `${{NAME}}` are supported after `$`"),
    }
    Ok(())
}

/// `$'...'`, which browsers use when they copy a request with special characters.
fn read_ansi_quoted(characters: &mut Peekable<Chars>, word: &mut Vec<u8>) -> Result<()> {
    loop {
        match characters.next().context("a `$'` is never closed")? {
            '\'' => return Ok(()),
            '\\' => read_ansi_escape(characters, word)?,
            other => push(word, other),
        }
    }
}

fn read_ansi_escape(characters: &mut Peekable<Chars>, word: &mut Vec<u8>) -> Result<()> {
    const HEX: u32 = 16;
    const OCTAL: u32 = 8;
    match characters.next().context("a `$'` is never closed")? {
        'n' => word.push(b'\n'),
        't' => word.push(b'\t'),
        'r' => word.push(b'\r'),
        'x' => word.push(u8::try_from(read_number(characters, HEX, 2)?)?),
        'u' => push(word, char::from_u32(read_number(characters, HEX, 4)?).context("invalid `\\u` escape")?),
        'U' => push(word, char::from_u32(read_number(characters, HEX, 8)?).context("invalid `\\U` escape")?),
        first @ '0'..='7' => {
            let rest = characters.clone().take(2).take_while(|c| c.is_digit(OCTAL)).count();
            let digits: String = std::iter::once(first).chain(characters.by_ref().take(rest)).collect();
            word.push(u8::from_str_radix(&digits, OCTAL).ok().context("invalid octal escape")?);
        }
        other @ ('\'' | '"' | '\\' | '?') => push(word, other),
        _ => bail!("unknown escape inside `$'`"),
    }
    Ok(())
}

fn read_number(characters: &mut Peekable<Chars>, radix: u32, most_digits: usize) -> Result<u32> {
    let mut digits = String::new();
    while digits.len() < most_digits
        && let Some(digit) = characters.next_if(|c| c.is_digit(radix))
    {
        digits.push(digit);
    }
    u32::from_str_radix(&digits, radix).ok().context("invalid escape inside `$'`")
}

#[cfg(test)]
mod tests;
