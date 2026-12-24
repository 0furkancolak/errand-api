use std::fs::File;
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use clap::ValueEnum;
use ureq::http::{HeaderName, header};

use super::Noted;
use crate::form::{FieldContent, FormField};
use crate::limited_read::read_text;
use crate::mask::is_sensitive;
use crate::request::{Header, Method, SavedRequest};
use crate::store::MAX_REQUEST_FILE_BYTES;
use crate::{shell_words, template};

const FORM_TYPE: &str = "application/x-www-form-urlencoded";
const JSON_TYPE: &str = "application/json";

/// Short options with the long name that `apply` knows them by.
const SHORT_OPTIONS: &[(char, &str)] = &[
    ('X', "request"),
    ('H', "header"),
    ('d', "data"),
    ('F', "form"),
    ('u', "user"),
    ('A', "user-agent"),
    ('e', "referer"),
    ('b', "cookie"),
    ('I', "head"),
    ('G', "get"),
    ('L', "location"),
    ('k', "insecure"),
    ('m', "max-time"),
    ('s', "silent"),
    ('S', "show-error"),
    ('v', "verbose"),
    ('i', "include"),
    ('f', "fail"),
    ('g', "globoff"),
    ('N', "no-buffer"),
    ('#', "progress-bar"),
    ('o', "output"),
    ('w', "write-out"),
];

const OPTIONS_WITH_VALUE: &[&str] = &[
    "request",
    "header",
    "data",
    "data-ascii",
    "data-raw",
    "data-binary",
    "data-urlencode",
    "json",
    "form",
    "form-string",
    "user",
    "user-agent",
    "referer",
    "cookie",
    "url",
    "max-time",
    "connect-timeout",
    "output",
    "write-out",
];

/// Headers that this program writes itself, or whose value would ask for an answer it cannot read.
const SKIPPED_HEADERS: [HeaderName; 3] =
    [header::CONTENT_LENGTH, header::TRANSFER_ENCODING, header::ACCEPT_ENCODING];

/// Reads a curl command. Errors name the option but never its value, which may be a secret.
pub fn import(command: &str) -> Result<Noted<SavedRequest>> {
    let mut words = shell_words::split(command)?.into_iter();
    let program = words.next().unwrap_or_default();
    ensure!(program == "curl" || program.ends_with("/curl"), "the command must start with `curl`");

    let mut parts = CurlParts::default();
    let mut only_addresses = false;
    while let Some(word) = words.next() {
        if only_addresses || !word.starts_with('-') || word == "-" {
            parts.set_url(word)?;
        } else if word == "--" {
            only_addresses = true;
        } else if let Some(name) = word.strip_prefix("--") {
            let value =
                if OPTIONS_WITH_VALUE.contains(&name) { Some(next_value(name, &mut words)?) } else { None };
            parts.apply(name, value.unwrap_or_default()).with_context(|| format!("curl option --{name}"))?;
        } else {
            apply_short_options(&mut parts, &word[1..], &mut words)?;
        }
    }
    parts.into_request()
}

fn next_value(name: &str, words: &mut impl Iterator<Item = String>) -> Result<String> {
    words.next().with_context(|| format!("curl option --{name} needs a value"))
}

/// `-sXPOST` is `-s -X POST`: the first option that takes a value takes the rest of the word.
fn apply_short_options(
    parts: &mut CurlParts,
    options: &str,
    words: &mut impl Iterator<Item = String>,
) -> Result<()> {
    for (index, letter) in options.char_indices() {
        let known = SHORT_OPTIONS.iter().find(|(short, _)| *short == letter);
        let (_, name) = known.with_context(|| format!("curl option -{letter} is not supported"))?;
        let in_option = || format!("curl option -{letter}");
        if !OPTIONS_WITH_VALUE.contains(name) {
            parts.apply(name, String::new()).with_context(in_option)?;
            continue;
        }
        let rest = &options[index + letter.len_utf8()..];
        let value = if rest.is_empty() { next_value(name, words)? } else { rest.to_owned() };
        return parts.apply(name, value).with_context(in_option);
    }
    Ok(())
}

#[derive(Default)]
struct CurlParts {
    url: Option<String>,
    method: Option<Method>,
    headers: Vec<Header>,
    /// Joined with `&`, as curl does.
    data: Vec<String>,
    /// The type curl announces for `data` unless a header says otherwise.
    data_type: Option<&'static str>,
    keeps_type_unset: bool,
    form: Vec<FormField>,
    data_goes_to_query: bool,
    notes: Vec<String>,
}

impl CurlParts {
    fn apply(&mut self, name: &str, value: String) -> Result<()> {
        match name {
            "url" => self.set_url(value)?,
            "request" => self.method = Some(parse_method(&value)?),
            "head" => self.method = Some(Method::Head),
            "get" => self.data_goes_to_query = true,
            "header" => self.add_header_line(value)?,
            "user-agent" => self.add_header("User-Agent", &value)?,
            "referer" => self.add_header("Referer", &value)?,
            "cookie" => {
                ensure!(
                    value.contains('=') || template::has_variables(&value),
                    "cookie files are not supported"
                );
                self.add_header("Cookie", &value)?;
            }
            "user" => self.add_header("Authorization", &basic_credentials(&value)?)?,
            "data" | "data-ascii" => self.add_data(read_data(value, LineEnds::Remove)?),
            "data-binary" => self.add_data(read_data(value, LineEnds::Keep)?),
            "data-raw" => self.add_data(value),
            "data-urlencode" => self.add_data(encode_data(&value)?),
            "json" => {
                self.add_data(read_data(value, LineEnds::Keep)?);
                self.data_type = Some(JSON_TYPE);
                self.add_header("Accept", JSON_TYPE)?;
            }
            "form" => self.form.push(parse_form_field(value)?),
            "form-string" => self.form.push(literal_form_field(&value)?),
            "location" => self.note("redirects are followed only with `send --follow`"),
            "insecure" => self.note("certificates are always checked, so --insecure was left out"),
            "max-time" | "connect-timeout" => self.note("use `send --timeout` to limit the time"),
            // These change only what curl prints, or name what this program does anyway.
            "silent" | "show-error" | "verbose" | "include" | "fail" | "globoff" | "no-buffer"
            | "progress-bar" | "output" | "write-out" | "compressed" | "http1.1" => {}
            _ => bail!("not supported"),
        }
        Ok(())
    }

    fn note(&mut self, note: &str) {
        self.notes.push(note.to_owned());
    }

    fn set_url(&mut self, url: String) -> Result<()> {
        ensure!(self.url.is_none(), "the command has more than one address");
        // curl adds the scheme itself.
        let is_complete = url.contains("://") || template::starts_with_variable(&url);
        self.url = Some(if is_complete { url } else { format!("http://{url}") });
        Ok(())
    }

    fn add_data(&mut self, data: String) {
        self.data.push(data);
        self.data_type.get_or_insert(FORM_TYPE);
    }

    fn add_header(&mut self, name: &str, value: &str) -> Result<()> {
        self.add_header_line(format!("{name}: {value}"))
    }

    fn add_header_line(&mut self, line: String) -> Result<()> {
        ensure!(!line.starts_with('@'), "header files are not supported");
        let line = match line.strip_suffix(';') {
            Some(name) if !name.contains(':') => format!("{name}:"),
            _ if line.trim_end().ends_with(':') => {
                self.keeps_type_unset |=
                    is_name(line.trim_end().trim_end_matches(':'), &header::CONTENT_TYPE);
                return Ok(());
            }
            _ => line,
        };
        let name = line.split(':').next().unwrap_or_default().to_owned();
        if SKIPPED_HEADERS.iter().any(|skipped| is_name(&name, skipped)) {
            self.notes.push(format!("header {name} was left out, because it is set automatically"));
            return Ok(());
        }
        let header = Header::try_from(line)?;
        if is_sensitive(&name) && !header.value.is_empty() && !template::has_variables(&header.value) {
            self.notes.push(format!(
                "the value of {name} was saved as it is; a variable would keep it out of the file"
            ));
        }
        self.headers.push(header);
        Ok(())
    }

    fn into_request(mut self) -> Result<Noted<SavedRequest>> {
        let mut url = self.url.take().context("the command has no address")?;
        let mut body = (!self.data.is_empty()).then(|| self.data.join("&"));
        if self.data_goes_to_query {
            if let Some(query) = body.take() {
                url = add_query(&url, &query);
            }
        } else if let Some(data_type) = self.data_type {
            self.add_default_type(data_type)?;
        }
        let has_content = body.is_some() || !self.form.is_empty();
        let implied = if has_content { Method::Post } else { Method::Get };
        let method = self.method.unwrap_or(implied);
        let request = SavedRequest { method, url, headers: self.headers, body, form: self.form };
        request.validate()?;
        Ok(Noted { value: request, notes: self.notes })
    }

    fn add_default_type(&mut self, data_type: &str) -> Result<()> {
        let is_set = self.headers.iter().any(|header| header.is(&header::CONTENT_TYPE));
        if is_set || self.keeps_type_unset {
            return Ok(());
        }
        self.add_header("Content-Type", data_type)
    }
}

fn is_name(name: &str, header: &HeaderName) -> bool {
    name.trim().eq_ignore_ascii_case(header.as_str())
}

fn parse_method(name: &str) -> Result<Method> {
    Method::from_str(name, true).ok().context("unknown method")
}

fn basic_credentials(user: &str) -> Result<String> {
    ensure!(!template::has_variables(user), "write an Authorization header with a variable instead");
    ensure!(user.contains(':'), "a password is expected after `:`");
    Ok(format!("Basic {}", STANDARD.encode(user)))
}

#[derive(Clone, Copy, PartialEq)]
enum LineEnds {
    Remove,
    Keep,
}

/// `@path` stands for the content of a file. It is read now and becomes part of the request.
fn read_data(value: String, line_ends: LineEnds) -> Result<String> {
    let Some(path) = value.strip_prefix('@') else {
        return Ok(value);
    };
    ensure!(path != "-", "reading standard input is not supported");
    let text = File::open(Path::new(path))
        .map_err(Into::into)
        .and_then(|file| read_text(file, MAX_REQUEST_FILE_BYTES))
        .with_context(|| format!("cannot read {path}"))?;
    Ok(if line_ends == LineEnds::Remove { text.replace(['\r', '\n'], "") } else { text })
}

/// `name=text` encodes only the text, `=text` and `text` stand alone.
fn encode_data(value: &str) -> Result<String> {
    let (name, text) = match value.split_once('=') {
        Some((name, text)) => (name, text),
        None => ("", value),
    };
    let names_a_file = name.contains('@') || (name.is_empty() && value.starts_with('@'));
    ensure!(!names_a_file, "files are not supported");
    let text = template::map_literals(text, percent_encode)?;
    Ok(if name.is_empty() { text } else { format!("{name}={text}") })
}

fn percent_encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded += &format!("%{byte:02X}");
        }
    }
    encoded
}

fn add_query(url: &str, query: &str) -> String {
    let (address, fragment) = url.split_once('#').map_or((url, None), |(a, f)| (a, Some(f)));
    let separator = if address.contains('?') { '&' } else { '?' };
    let fragment = fragment.map(|fragment| format!("#{fragment}")).unwrap_or_default();
    format!("{address}{separator}{query}{fragment}")
}

fn parse_form_field(field: String) -> Result<FormField> {
    let value = field.split_once('=').map(|(_, value)| value).unwrap_or_default();
    ensure!(!value.starts_with('<'), "text from a file is not supported");
    ensure!(!value.contains(";filename="), "a different file name is not supported");
    ensure!(value.starts_with('@') || !value.contains(";type="), "a type is supported only for files");
    if value.starts_with('@') {
        return FormField::try_from(field.replacen("=@\"", "=@", 1).trim_end_matches('"').to_owned())?
            .with_absolute_path();
    }
    literal_form_field(&field)
}

fn literal_form_field(field: &str) -> Result<FormField> {
    let (name, text) = field.split_once('=').context("a form field must look like `name=value`")?;
    ensure!(!name.is_empty(), "a form field needs a name before `=`");
    Ok(FormField { name: name.to_owned(), content: FieldContent::Text(text.to_owned()) })
}
