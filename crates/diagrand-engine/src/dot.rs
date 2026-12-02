//! Reading Graphviz's DOT: a graph written as text, which is how a diagram
//! is most easily described by someone who cannot draw it.
//!
//! ```text
//! digraph signing_in {
//!     node [shape=box];
//!     start [label="Start", shape=circle];
//!     start -> enter -> correct;
//!     correct -> welcome [label="yes"];
//!     correct -> enter [label="no"];
//! }
//! ```
//!
//! This reads the language whole (nodes, edges, defaults, subgraphs,
//! quoted and joined strings, comments) and keeps of it what a diagram is
//! made from: the nodes and the edges, each with its attributes as they
//! were written, and the attributes of the graph. What the attributes mean
//! is for whoever builds the diagram. A subgraph is read for what is in it
//! and is not otherwise kept. This is only the reading of a text: nothing
//! of Graphviz's is run or needed.
//!
//! A file is data: there are caps on how much is taken, and an error says
//! which line is wrong.

use std::collections::BTreeMap;

/// The most nodes and the most edges a graph is read with.
pub const MOST_NODES: usize = 5_000;
pub const MOST_EDGES: usize = 20_000;

/// The largest text read as a graph, in bytes.
pub const LARGEST: usize = 4 * 1024 * 1024;

/// How deep subgraphs may be one inside another.
const DEEPEST: usize = 32;

/// A node of a graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// What the node is called in the text.
    pub id: String,
    /// Its attributes: the defaults in force where it was first met, and
    /// then its own.
    pub attributes: BTreeMap<String, String>,
}

/// An edge of a graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    pub tail: String,
    pub head: String,
    pub attributes: BTreeMap<String, String>,
}

/// A graph, as read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Graph {
    /// `digraph`, where an edge runs from one node to another; or
    /// `graph`, where it only joins them.
    pub directed: bool,
    /// The name after `digraph`, if there is one.
    pub name: Option<String>,
    /// The attributes of the graph itself: `rankdir`, `label`.
    pub attributes: BTreeMap<String, String>,
    /// In the order first met.
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    /// A name, a number or a string: all are one kind of thing to DOT.
    Id(String),
    /// A name that was not in quotes, which may be a keyword.
    Word(String),
    Open,
    Close,
    OpenSquare,
    CloseSquare,
    Semicolon,
    Comma,
    Equals,
    Colon,
    Plus,
    /// `->` or `--`.
    Arrow(bool),
}

/// Splits the text into tokens, each with the line it is on.
fn tokens(text: &str) -> Result<Vec<(Token, usize)>, String> {
    let mut found = Vec::new();
    let mut line = 1;
    let mut rest = text.chars().peekable();
    let mut at_line_start = true;
    while let Some(c) = rest.next() {
        let was_line_start = std::mem::replace(&mut at_line_start, false);
        let token = match c {
            '\n' => {
                line += 1;
                at_line_start = true;
                continue;
            }
            c if c.is_whitespace() => {
                at_line_start = was_line_start;
                continue;
            }
            // A line for the C preprocessor, which is passed over.
            '#' if was_line_start => {
                for skipped in rest.by_ref() {
                    if skipped == '\n' {
                        line += 1;
                        at_line_start = true;
                        break;
                    }
                }
                continue;
            }
            '/' if rest.peek() == Some(&'/') => {
                for skipped in rest.by_ref() {
                    if skipped == '\n' {
                        line += 1;
                        at_line_start = true;
                        break;
                    }
                }
                continue;
            }
            '/' if rest.peek() == Some(&'*') => {
                rest.next();
                let mut last = ' ';
                let mut closed = false;
                for skipped in rest.by_ref() {
                    if skipped == '\n' {
                        line += 1;
                    }
                    if last == '*' && skipped == '/' {
                        closed = true;
                        break;
                    }
                    last = skipped;
                }
                if !closed {
                    return Err(format!("line {line}: a comment is not closed"));
                }
                continue;
            }
            '{' => Token::Open,
            '}' => Token::Close,
            '[' => Token::OpenSquare,
            ']' => Token::CloseSquare,
            ';' => Token::Semicolon,
            ',' => Token::Comma,
            '=' => Token::Equals,
            ':' => Token::Colon,
            '+' => Token::Plus,
            '-' if rest.peek() == Some(&'>') => {
                rest.next();
                Token::Arrow(true)
            }
            '-' if rest.peek() == Some(&'-') => {
                rest.next();
                Token::Arrow(false)
            }
            '"' => {
                let began = line;
                let mut text = String::new();
                let mut closed = false;
                while let Some(inner) = rest.next() {
                    match inner {
                        '"' => {
                            closed = true;
                            break;
                        }
                        // Only a quote is escaped here. Every other
                        // backslash is the label's own (`\n`, `\l`), and
                        // one at the end of a line joins it to the next.
                        '\\' => match rest.next() {
                            Some('"') => text.push('"'),
                            Some('\n') => line += 1,
                            Some(other) => {
                                text.push('\\');
                                text.push(other);
                            }
                            None => {}
                        },
                        '\n' => {
                            line += 1;
                            text.push('\n');
                        }
                        other => text.push(other),
                    }
                }
                if !closed {
                    return Err(format!("line {began}: a \" is not closed"));
                }
                Token::Id(text)
            }
            // A label written as HTML: taken as it stands, less its tags.
            '<' => {
                let began = line;
                let mut depth = 1;
                let mut text = String::new();
                let mut in_tag = false;
                for inner in rest.by_ref() {
                    match inner {
                        '<' => {
                            depth += 1;
                            in_tag = true;
                        }
                        '>' => {
                            depth -= 1;
                            in_tag = false;
                            if depth == 0 {
                                break;
                            }
                        }
                        '\n' => {
                            line += 1;
                            if !in_tag {
                                text.push(' ');
                            }
                        }
                        other if !in_tag => text.push(other),
                        _ => {}
                    }
                }
                if depth != 0 {
                    return Err(format!("line {began}: a < is not closed"));
                }
                Token::Id(text.split_whitespace().collect::<Vec<_>>().join(" "))
            }
            c if c.is_alphanumeric() || c == '_' || c == '.' || c == '-' => {
                let mut word = String::from(c);
                let numeral = c.is_ascii_digit() || c == '.' || c == '-';
                while let Some(&next) = rest.peek() {
                    let part = if numeral {
                        next.is_ascii_digit() || next == '.'
                    } else {
                        next.is_alphanumeric() || next == '_'
                    };
                    if !part {
                        break;
                    }
                    word.push(next);
                    rest.next();
                }
                if word == "-" || word == "." {
                    return Err(format!("line {line}: a {word} stands by itself"));
                }
                if numeral {
                    Token::Id(word)
                } else {
                    Token::Word(word)
                }
            }
            other => {
                return Err(format!(
                    "line {line}: {other:?} is not part of the DOT language"
                ));
            }
        };
        found.push((token, line));
    }
    Ok(found)
}

type Attributes = BTreeMap<String, String>;

/// The defaults in force at one depth of subgraph.
#[derive(Clone, Default)]
struct Defaults {
    node: Attributes,
    edge: Attributes,
}

struct Reader {
    tokens: Vec<(Token, usize)>,
    at: usize,
    graph: Graph,
}

impl Reader {
    fn line(&self) -> usize {
        self.tokens
            .get(self.at)
            .or(self.tokens.last())
            .map_or(1, |(_, line)| *line)
    }

    fn wrong<T>(&self, why: &str) -> Result<T, String> {
        Err(format!("line {}: {why}", self.line()))
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at).map(|(token, _)| token)
    }

    fn eat(&mut self, token: &Token) -> bool {
        let there = self.peek() == Some(token);
        if there {
            self.at += 1;
        }
        there
    }

    /// Whether the next token is this keyword, in capitals or not.
    fn keyword(&self, word: &str) -> bool {
        matches!(self.peek(), Some(Token::Word(found)) if found.eq_ignore_ascii_case(word))
    }

    /// A name, a number or a string, with any strings joined to it by `+`.
    fn id(&mut self) -> Option<String> {
        let mut whole = match self.peek()? {
            Token::Id(text) | Token::Word(text) => text.clone(),
            _ => return None,
        };
        self.at += 1;
        while self.peek() == Some(&Token::Plus) {
            let Some((Token::Id(more), _)) = self.tokens.get(self.at + 1) else {
                break;
            };
            whole.push_str(more);
            self.at += 2;
        }
        Some(whole)
    }

    /// `[a=b, c=d] [e=f]`: every list that follows, into one.
    fn attribute_lists(&mut self) -> Result<Attributes, String> {
        let mut attributes = Attributes::new();
        while self.eat(&Token::OpenSquare) {
            loop {
                if self.eat(&Token::CloseSquare) {
                    break;
                }
                let Some(name) = self.id() else {
                    return self.wrong("an attribute is a name, an = and a value");
                };
                // A name by itself is the same as `name=true`.
                let value = if self.eat(&Token::Equals) {
                    match self.id() {
                        Some(value) => value,
                        None => return self.wrong("an = is followed by a value"),
                    }
                } else {
                    "true".to_owned()
                };
                attributes.insert(name, value);
                let _ = self.eat(&Token::Comma) || self.eat(&Token::Semicolon);
            }
        }
        Ok(attributes)
    }

    /// Makes sure a node is known, with the defaults in force if it is new.
    fn meet(&mut self, id: &str, defaults: &Defaults) -> Result<usize, String> {
        if let Some(at) = self.graph.nodes.iter().position(|node| node.id == id) {
            return Ok(at);
        }
        if self.graph.nodes.len() >= MOST_NODES {
            return self.wrong(&format!(
                "a graph of more than {MOST_NODES} nodes is not read"
            ));
        }
        self.graph.nodes.push(Node {
            id: id.to_owned(),
            attributes: defaults.node.clone(),
        });
        Ok(self.graph.nodes.len() - 1)
    }

    /// One end of an edge, or a statement by itself: a node, or a
    /// subgraph. Returns the nodes it stands for.
    fn end(&mut self, defaults: &Defaults, depth: usize) -> Result<Option<Vec<String>>, String> {
        if self.keyword("subgraph") {
            self.at += 1;
            if self.peek() != Some(&Token::Open) {
                let _ = self.id();
            }
        }
        if self.eat(&Token::Open) {
            let before = self.graph.nodes.len();
            let mut named: Vec<String> = Vec::new();
            self.statements(defaults.clone(), depth + 1, &mut named)?;
            if !self.eat(&Token::Close) {
                return self.wrong("a { is not closed");
            }
            // What the subgraph stands for: every node first met in it,
            // and every node named in it.
            let mut inside: Vec<String> = self.graph.nodes[before..]
                .iter()
                .map(|node| node.id.clone())
                .collect();
            for id in named {
                if !inside.contains(&id) {
                    inside.push(id);
                }
            }
            return Ok(Some(inside));
        }
        let Some(id) = self.id() else {
            return Ok(None);
        };
        // A port, and a compass point after it: which side a line meets
        // the node on. Not kept.
        while self.eat(&Token::Colon) {
            if self.id().is_none() {
                return self.wrong("a : is followed by the name of a port");
            }
        }
        Ok(Some(vec![id]))
    }

    /// The statements of a graph or a subgraph, up to its closing brace.
    /// `named` gathers every node named at this depth.
    fn statements(
        &mut self,
        mut defaults: Defaults,
        depth: usize,
        named: &mut Vec<String>,
    ) -> Result<(), String> {
        if depth > DEEPEST {
            return self.wrong("subgraphs are too deep, one inside another");
        }
        loop {
            while self.eat(&Token::Semicolon) {}
            match self.peek() {
                None | Some(Token::Close) => return Ok(()),
                _ => {}
            }
            // `node [...]`, `edge [...]`, `graph [...]`: what holds from
            // here on, at this depth.
            let default_for = ["node", "edge", "graph"]
                .into_iter()
                .find(|word| self.keyword(word))
                .filter(|_| matches!(self.tokens.get(self.at + 1), Some((Token::OpenSquare, _))));
            if let Some(which) = default_for {
                self.at += 1;
                let attributes = self.attribute_lists()?;
                match which {
                    "node" => defaults.node.extend(attributes),
                    "edge" => defaults.edge.extend(attributes),
                    // Only the outermost graph's attributes are the
                    // graph's; a subgraph's are its own affair.
                    _ if depth == 0 => self.graph.attributes.extend(attributes),
                    _ => {}
                }
                continue;
            }
            // `name = value`: an attribute of the graph.
            if matches!(self.tokens.get(self.at + 1), Some((Token::Equals, _)))
                && !matches!(self.peek(), Some(Token::Open))
            {
                let (Some(name), true, Some(value)) =
                    (self.id(), self.eat(&Token::Equals), self.id())
                else {
                    return self.wrong("an attribute is a name, an = and a value");
                };
                if depth == 0 {
                    self.graph.attributes.insert(name, value);
                }
                continue;
            }
            let Some(first) = self.end(&defaults, depth)? else {
                return self.wrong("a statement begins with a node, a subgraph or an attribute");
            };
            let mut ends = vec![first];
            let mut directed = Vec::new();
            while let Some(Token::Arrow(arrow)) = self.peek() {
                directed.push(*arrow);
                self.at += 1;
                match self.end(&defaults, depth)? {
                    Some(next) => ends.push(next),
                    None => return self.wrong("a line runs to a node or to a subgraph"),
                }
            }
            let own = self.attribute_lists()?;
            for id in ends.iter().flatten() {
                self.meet(id, &defaults)?;
                if !named.contains(id) {
                    named.push(id.clone());
                }
            }
            if ends.len() == 1 {
                // A node by itself: its attributes are its own.
                for id in &ends[0] {
                    let at = self.meet(id, &defaults)?;
                    self.graph.nodes[at].attributes.extend(own.clone());
                }
                continue;
            }
            let mut attributes = defaults.edge.clone();
            attributes.extend(own);
            for pair in ends.windows(2) {
                for tail in &pair[0] {
                    for head in &pair[1] {
                        if self.graph.edges.len() >= MOST_EDGES {
                            return self.wrong(&format!(
                                "a graph of more than {MOST_EDGES} edges is not read"
                            ));
                        }
                        self.graph.edges.push(Edge {
                            tail: tail.clone(),
                            head: head.clone(),
                            attributes: attributes.clone(),
                        });
                    }
                }
            }
        }
    }
}

/// Reads a graph written in DOT. An error says which line is wrong, and
/// holds nothing of the text but that.
pub fn parse(text: &str) -> Result<Graph, String> {
    if text.len() > LARGEST {
        return Err("it is too large to be read as a graph".into());
    }
    // What is not DOT at all is told by how it begins, and that is said
    // before anything about a character further on that DOT has no use
    // for: so the first words of the first line are looked at by
    // themselves.
    let opening = text.lines().find(|line| {
        let line = line.trim();
        !line.is_empty() && !line.starts_with("//") && !line.starts_with('#')
    });
    let begins = opening.is_some_and(|line| {
        line.split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .filter(|word| !word.is_empty())
            .take(2)
            .any(|word| word.eq_ignore_ascii_case("digraph") || word.eq_ignore_ascii_case("graph"))
    });
    if !begins && !text.trim_start().starts_with("/*") {
        return Err("line 1: a graph begins with the word digraph or graph".into());
    }
    let mut reader = Reader {
        tokens: tokens(text)?,
        at: 0,
        graph: Graph::default(),
    };
    if reader.keyword("strict") {
        reader.at += 1;
    }
    reader.graph.directed = if reader.keyword("digraph") {
        true
    } else if reader.keyword("graph") {
        false
    } else {
        return reader.wrong("a graph begins with the word digraph or graph");
    };
    reader.at += 1;
    if reader.peek() != Some(&Token::Open) {
        reader.graph.name = reader.id();
    }
    if !reader.eat(&Token::Open) {
        return reader.wrong("the graph's contents are in braces: { … }");
    }
    reader.statements(Defaults::default(), 0, &mut Vec::new())?;
    if !reader.eat(&Token::Close) {
        return reader.wrong("the graph's { is not closed");
    }
    if reader.peek().is_some() {
        return reader.wrong("there is something after the end of the graph");
    }
    Ok(reader.graph)
}

/// The text of a label: `\n` is a new line, as are `\l` and `\r`, which
/// in Graphviz also say how the line before them is set; `\N` is the
/// name of the node; `\\` is a backslash.
pub fn label(written: &str, node: &str) -> String {
    let mut text = String::new();
    let mut characters = written.chars();
    while let Some(c) = characters.next() {
        if c != '\\' {
            text.push(c);
            continue;
        }
        match characters.next() {
            Some('n' | 'l' | 'r') => text.push('\n'),
            Some('N') => text.push_str(node),
            Some('\\') => text.push('\\'),
            Some(other) => text.push(other),
            None => {}
        }
    }
    text.trim_end_matches('\n').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(graph: &Graph) -> Vec<&str> {
        graph.nodes.iter().map(|node| node.id.as_str()).collect()
    }

    fn joins(graph: &Graph) -> Vec<(&str, &str)> {
        graph
            .edges
            .iter()
            .map(|edge| (edge.tail.as_str(), edge.head.as_str()))
            .collect()
    }

    #[test]
    fn a_graph_is_read_with_its_nodes_edges_and_attributes() {
        let graph = parse(
            "// Signing in.\n\
             digraph signing_in {\n\
             \x20   rankdir=LR; /* across */\n\
             \x20   node [shape=box, color=\"#336699\"];\n\
             \x20   start [label=\"Start\", shape=circle];\n\
             \x20   start -> enter -> correct;\n\
             \x20   correct -> welcome [label=\"yes\"]\n\
             \x20   correct -> enter [label=\"no\" style=dashed];\n\
             # 1 \"a line for another program\"\n\
             }\n",
        )
        .unwrap();
        assert!(graph.directed);
        assert_eq!(graph.name.as_deref(), Some("signing_in"));
        assert_eq!(graph.attributes["rankdir"], "LR");
        assert_eq!(ids(&graph), ["start", "enter", "correct", "welcome"]);
        assert_eq!(
            joins(&graph),
            [
                ("start", "enter"),
                ("enter", "correct"),
                ("correct", "welcome"),
                ("correct", "enter")
            ]
        );
        // Its own attributes over the defaults in force when it was met.
        assert_eq!(graph.nodes[0].attributes["shape"], "circle");
        assert_eq!(graph.nodes[0].attributes["color"], "#336699");
        assert_eq!(graph.nodes[0].attributes["label"], "Start");
        assert_eq!(graph.nodes[1].attributes["shape"], "box");
        assert_eq!(graph.edges[2].attributes["label"], "yes");
        assert_eq!(graph.edges[3].attributes["style"], "dashed");
        assert!(graph.edges[0].attributes.is_empty());
    }

    #[test]
    fn the_odder_parts_of_the_language_are_read_too() {
        let graph = parse(
            "strict GRAPH {\n\
             \x20 a -- b -- c;\n\
             \x20 \"two words\" -- 3.5 -- -7;\n\
             \x20 x [label=\"a \\\"quoted\\\" word\\nand a line\" + \" joined\"];\n\
             \x20 y [label=<<b>bold</b> and <i>plain</i>>];\n\
             \x20 a:port:ne -- x:w;\n\
             \x20 subgraph cluster_one { node [shape=diamond]; p; q -- r }\n\
             \x20 { s t } -- u;\n\
             \x20 edge [color=red];\n\
             \x20 a -- { v w } [penwidth=2]\n\
             \x20 z [bold]\n\
             }",
        )
        .unwrap();
        assert!(!graph.directed);
        assert_eq!(graph.name, None);
        assert_eq!(
            ids(&graph),
            [
                "a",
                "b",
                "c",
                "two words",
                "3.5",
                "-7",
                "x",
                "y",
                "p",
                "q",
                "r",
                "s",
                "t",
                "u",
                "v",
                "w",
                "z"
            ]
        );
        let node = |id: &str| graph.nodes.iter().find(|node| node.id == id).unwrap();
        assert_eq!(
            node("x").attributes["label"],
            "a \"quoted\" word\\nand a line joined"
        );
        assert_eq!(node("y").attributes["label"], "bold and plain");
        // What is said of nodes inside a subgraph holds only inside it.
        assert_eq!(node("p").attributes["shape"], "diamond");
        assert!(!node("u").attributes.contains_key("shape"));
        assert_eq!(node("z").attributes["bold"], "true");
        let all = joins(&graph);
        for pair in [
            ("a", "x"),
            ("q", "r"),
            ("s", "u"),
            ("t", "u"),
            ("a", "v"),
            ("a", "w"),
        ] {
            assert!(all.contains(&pair), "{pair:?}");
        }
        let last = graph.edges.last().unwrap();
        assert_eq!(last.attributes["color"], "red");
        assert_eq!(last.attributes["penwidth"], "2");
        // A label's own escapes are turned when it is used.
        assert_eq!(label("one\\ltwo\\l", "n"), "one\ntwo");
        assert_eq!(label("\\N is here", "n"), "n is here");
        assert_eq!(label("a\\\\b", "n"), "a\\b");
        // An empty graph is a graph.
        assert_eq!(parse("digraph {}").unwrap().nodes.len(), 0);
        assert_eq!(parse("digraph G { a; a; a -> a }").unwrap().nodes.len(), 1);
    }

    #[test]
    fn what_is_wrong_is_said_with_its_line_and_too_much_is_refused() {
        for (text, said) in [
            ("", "line 1: a graph begins with the word digraph or graph"),
            ("flowchart TD\n", "line 1: a graph begins with"),
            (
                "digraph G\n a -> b",
                "line 2: the graph's contents are in braces",
            ),
            (
                "digraph {\n a -> ;\n}",
                "line 2: a line runs to a node or to a subgraph",
            ),
            (
                "digraph {\n a [label=];\n}",
                "line 2: an = is followed by a value",
            ),
            (
                "digraph {\n\n a [label=\"open];\n}",
                "line 3: a \" is not closed",
            ),
            ("digraph {\n a -> b\n", "the graph's { is not closed"),
            (
                "digraph { a } b",
                "there is something after the end of the graph",
            ),
            ("digraph { a ^ b }", "'^' is not part of the DOT language"),
            ("digraph { /* open", "a comment is not closed"),
            ("digraph { a [label=<b }", "a < is not closed"),
        ] {
            let error = parse(text).unwrap_err();
            assert!(error.contains(said), "{text:?}: {error}");
        }
        let deep = format!("digraph {{ {} a {} }}", "{".repeat(40), "}".repeat(40));
        assert!(parse(&deep).unwrap_err().contains("too deep"));
        let many: String = (0..MOST_NODES + 1).map(|n| format!("n{n};")).collect();
        let error = parse(&format!("digraph {{ {many} }}")).unwrap_err();
        assert!(error.contains("more than 5000 nodes"), "{error}");
        let wide = "digraph { {a b c d e f g h i j k l m n o p q r s t} -> \
                    {a b c d e f g h i j k l m n o p q r s t} }";
        assert_eq!(parse(wide).unwrap().edges.len(), 400);
    }
}
