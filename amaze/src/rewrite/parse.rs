//! A reader for the subset of `MarkovJunior`'s XML that the engine runs.

use super::rule::Rule;
use super::{Node, NodeKind, ParseError, Program};
use crate::prelude_alloc::*;

/// An XML element: its name, attributes and children.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Element {
    /// Tag name.
    name: String,
    /// Attributes in document order.
    attributes: Vec<(String, String)>,
    /// Child elements.
    children: Vec<Element>,
}

impl Element {
    /// Returns the attribute `key`, if present.
    fn attribute(&self, key: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// The deepest nesting of elements a program may use.
const MAX_DEPTH: usize = 256;

/// Parses `text` into a program.
pub(super) fn program(text: &str) -> Result<Program, ParseError> {
    let mut cursor = Cursor {
        text,
        at: 0,
        depth: 0,
    };
    let root = cursor.element()?.ok_or(ParseError::Syntax(0))?;
    let values: Vec<char> = root
        .attribute("values")
        .ok_or(ParseError::MissingAttribute("values"))?
        .chars()
        .collect();
    if values.is_empty() || values.len() > 255 {
        return Err(ParseError::MissingAttribute("values"));
    }

    let origin = root
        .attribute("origin")
        .is_some_and(|v| v.eq_ignore_ascii_case("true"));
    let root = node(&root, &values)?;

    Ok(Program {
        values,
        origin,
        root,
    })
}

/// Builds the node for `element`.
fn node(element: &Element, values: &[char]) -> Result<Node, ParseError> {
    let kind = match element.name.as_str() {
        "one" => NodeKind::One,
        "all" => NodeKind::All,
        "prl" => NodeKind::Parallel,
        "sequence" => NodeKind::Sequence,
        "markov" => NodeKind::Markov,
        other => return Err(ParseError::UnknownTag(other.to_owned())),
    };

    let steps = element
        .attribute("steps")
        .map(|s| s.parse().map_err(|_| ParseError::BadNumber("steps")))
        .transpose()?;
    let chance = element
        .attribute("p")
        .map(|s| s.parse::<f64>().map_err(|_| ParseError::BadNumber("p")))
        .transpose()?
        .unwrap_or(1.0);
    let mut node = Node {
        kind,
        steps,
        chance: chance.clamp(0.0, 1.0),
        rules: Vec::new(),
        children: Vec::new(),
    };

    if matches!(kind, NodeKind::Sequence | NodeKind::Markov) {
        node.children = element
            .children
            .iter()
            .map(|child| self::node(child, values))
            .collect::<Result<_, _>>()?;
        return Ok(node);
    }

    let symmetric = element.attribute("symmetry").is_none_or(|s| s != "()");
    if element.attribute("in").is_some() {
        node.rules
            .extend(orientations(rule(element, values)?, symmetric));
    }

    for child in element.children.iter().filter(|c| c.name == "rule") {
        node.rules
            .extend(orientations(rule(child, values)?, symmetric));
    }

    Ok(node)
}

/// Returns every rotation and reflection of `rule`, or only `rule` when not `symmetric`.
fn orientations(rule: Rule, symmetric: bool) -> Vec<Rule> {
    if symmetric {
        rule.variants()
    } else {
        vec![rule]
    }
}

/// Builds the rule from the `in` and `out` attributes of `element`.
fn rule(element: &Element, values: &[char]) -> Result<Rule, ParseError> {
    let input = pattern(
        element
            .attribute("in")
            .ok_or(ParseError::MissingAttribute("in"))?,
        values,
    )?;
    let output = pattern(
        element
            .attribute("out")
            .ok_or(ParseError::MissingAttribute("out"))?,
        values,
    )?;
    if input.0 != output.0 || input.1 != output.1 {
        return Err(ParseError::RuleShape);
    }

    Ok(Rule {
        width: input.0,
        height: input.1,
        input: input.2,
        output: output.2,
    })
}

/// Parses a pattern of rows separated by `/`, returning its width, height and cells.
fn pattern(text: &str, values: &[char]) -> Result<(usize, usize, Vec<Option<u8>>), ParseError> {
    let rows: Vec<&str> = text.split('/').collect();
    let width = rows[0].chars().count();
    if width == 0 || rows.iter().any(|row| row.chars().count() != width) {
        return Err(ParseError::RuleShape);
    }

    let cells = rows
        .iter()
        .flat_map(|row| row.chars())
        .map(|c| match c {
            '*' => Ok(None),
            c => values
                .iter()
                .position(|&v| v == c)
                .map(|i| Some(u8::try_from(i).unwrap_or(u8::MAX)))
                .ok_or(ParseError::UnknownValue(c)),
        })
        .collect::<Result<_, _>>()?;

    Ok((width, rows.len(), cells))
}

/// A position in the text being read.
struct Cursor<'t> {
    /// The whole text.
    text: &'t str,
    /// Byte offset of the next character.
    at: usize,
    /// How many elements are open around the next character.
    depth: usize,
}

impl Cursor<'_> {
    /// Reads the next element and its children, or `None` at a closing tag or the end.
    fn element(&mut self) -> Result<Option<Element>, ParseError> {
        self.skip_space_and_comments();
        if self.rest().is_empty() || self.rest().starts_with("</") {
            return Ok(None);
        }

        self.expect('<')?;
        let name = self.word();
        let mut attributes = Vec::new();
        loop {
            self.skip_space_and_comments();
            if self.rest().starts_with("/>") {
                self.at += 2;
                return Ok(Some(Element {
                    name,
                    attributes,
                    children: Vec::new(),
                }));
            }

            if self.rest().starts_with('>') {
                self.at += 1;
                break;
            }

            let key = self.word();
            if key.is_empty() {
                return Err(ParseError::Syntax(self.at));
            }

            self.skip_space_and_comments();
            self.expect('=')?;
            self.skip_space_and_comments();
            attributes.push((key, self.quoted()?));
        }

        // Each open element costs a stack frame, so deep nesting is refused, not overflowed.
        if self.depth == MAX_DEPTH {
            return Err(ParseError::Syntax(self.at));
        }

        self.depth += 1;
        let mut children = Vec::new();
        while let Some(child) = self.element()? {
            children.push(child);
        }

        self.depth -= 1;
        self.closing(&name)?;
        Ok(Some(Element {
            name,
            attributes,
            children,
        }))
    }

    /// Reads `</name>`.
    fn closing(&mut self, name: &str) -> Result<(), ParseError> {
        self.skip_space_and_comments();
        let tag = format!("</{name}");
        if !self.rest().starts_with(&tag) {
            return Err(ParseError::Syntax(self.at));
        }

        self.at += tag.len();
        self.skip_space_and_comments();
        self.expect('>')
    }

    /// Reads a double- or single-quoted string.
    fn quoted(&mut self) -> Result<String, ParseError> {
        let quote = self
            .rest()
            .chars()
            .next()
            .filter(|&c| c == '"' || c == '\'')
            .ok_or(ParseError::Syntax(self.at))?;
        let end = self.rest()[1..]
            .find(quote)
            .ok_or(ParseError::Syntax(self.at))?;
        let value = self.rest()[1..=end].to_owned();
        self.at += end + 2;

        Ok(value)
    }

    /// Reads a name made of letters, digits, `_` and `-`.
    fn word(&mut self) -> String {
        let length = self
            .rest()
            .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-'))
            .unwrap_or(self.rest().len());
        let word = self.rest()[..length].to_owned();
        self.at += length;

        word
    }

    /// Consumes `c` or fails.
    fn expect(&mut self, c: char) -> Result<(), ParseError> {
        if self.rest().starts_with(c) {
            self.at += c.len_utf8();
            Ok(())
        } else {
            Err(ParseError::Syntax(self.at))
        }
    }

    /// Skips whitespace, `<!-- -->` comments and `<?xml ?>` declarations.
    fn skip_space_and_comments(&mut self) {
        loop {
            self.at = self.text.len() - self.rest().trim_start().len();
            let trimmed = self.rest();
            let end = if trimmed.starts_with("<!--") {
                trimmed.find("-->").map(|e| e + 3)
            } else if trimmed.starts_with("<?") {
                trimmed.find("?>").map(|e| e + 2)
            } else {
                None
            };

            match end {
                Some(end) => self.at += end,
                None => return,
            }
        }
    }

    /// Returns the unread text.
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }
}
