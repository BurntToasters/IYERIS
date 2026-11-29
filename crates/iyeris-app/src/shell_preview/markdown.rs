//! Failure inventory written before the Markdown renderer:
//!
//! - Malformed delimiters, nesting, or fences can lose text or panic; use a tolerant parser,
//!   cap depth, and preserve unsupported/raw HTML as inert text.
//! - Markdown past 64 KiB can be lost, while data past 100 KiB can leak into the preview; keep
//!   its 100 KiB byte cap, retain the 64 KiB text/code cap, and expose truncation in both modes.
//! - A read can split UTF-8 or admit binary data; retain the existing bounded reader's checks.
//! - Stale completions, replacement, refresh, selection changes, or close can revive old content;
//!   keep existing request/owner/tab checks and watcher lifecycle as the source of truth.
//! - Links, images, HTML, or code can navigate, fetch, or execute; render native nodes, show image
//!   alt text, keep HTML inert, and attach explicit activation only to validated http/https/mailto.
//! - The mode toggle can be inaccessible or reread the file; keep it Markdown-only and view-only.
//! - Assistive technology can miss structure or unsupported syntax can vanish; label semantic
//!   blocks and inline styles, preserve source mode, and retain unhandled content as readable text.

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use rune::tok::type_;
use rune::{Color, El, TextStyle, col, row, rule, text};

const MAX_CONTAINER_DEPTH: usize = 32;

#[derive(Clone, Copy)]
pub(crate) struct MarkdownColors {
    pub(crate) text: Color,
    pub(crate) secondary: Color,
    pub(crate) accent: Color,
    pub(crate) card: Color,
    pub(crate) separator: Color,
}

struct Document {
    blocks: Vec<Block>,
}

enum Block {
    Paragraph(Inline),
    Heading {
        level: u8,
        content: Inline,
    },
    Code {
        language: Option<String>,
        content: String,
    },
    List {
        start: Option<u64>,
        items: Vec<Vec<Block>>,
    },
    Quote(Vec<Block>),
    Table {
        alignments: Vec<CellAlignment>,
        head: Vec<Inline>,
        rows: Vec<Vec<Inline>>,
    },
    Rule,
    Literal(String),
}

#[derive(Clone, Copy, Default)]
enum CellAlignment {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Default)]
struct Inline {
    runs: Vec<InlineRun>,
}

struct InlineRun {
    text: String,
    style: RunStyle,
}

#[derive(Clone, Default, PartialEq, Eq)]
struct RunStyle {
    strong: bool,
    emphasis: bool,
    strike: bool,
    code: bool,
    link: Option<String>,
    image_alt: bool,
    task: Option<bool>,
}

enum Mark {
    Strong,
    Emphasis,
    Strike,
    Link(String),
    Image,
}

#[derive(Clone, Copy)]
enum AutolinkKind {
    Url { prefix_len: usize, www: bool },
    Email { end: usize },
}

#[derive(Default)]
struct InlineBuilder {
    inline: Inline,
    marks: Vec<Mark>,
}

#[derive(Clone, Copy)]
enum InlineKind {
    Paragraph,
    Heading(u8),
    TableCell,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FlatKind {
    Quote,
    List,
    Item,
}

enum Frame {
    Root(Vec<Block>),
    Quote(Vec<Block>),
    List {
        start: Option<u64>,
        items: Vec<Vec<Block>>,
    },
    Item(Vec<Block>),
    Table(TableBuilder),
    Flat(FlatKind),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TableSection {
    Header,
    Body,
}

struct TableBuilder {
    alignments: Vec<CellAlignment>,
    head: Vec<Inline>,
    rows: Vec<Vec<Inline>>,
    current_row: Vec<Inline>,
    section: Option<TableSection>,
}

impl TableBuilder {
    fn new(alignments: impl IntoIterator<Item = pulldown_cmark::Alignment>) -> Self {
        Self {
            alignments: alignments
                .into_iter()
                .map(|alignment| match alignment {
                    pulldown_cmark::Alignment::Center => CellAlignment::Center,
                    pulldown_cmark::Alignment::Right => CellAlignment::Right,
                    pulldown_cmark::Alignment::Left | pulldown_cmark::Alignment::None => {
                        CellAlignment::Left
                    }
                })
                .collect(),
            head: Vec::new(),
            rows: Vec::new(),
            current_row: Vec::new(),
            section: None,
        }
    }

    fn finish_section(&mut self, section: TableSection) {
        if self.section == Some(section) {
            let row = std::mem::take(&mut self.current_row);
            match section {
                TableSection::Header => self.head = row,
                TableSection::Body => self.rows.push(row),
            }
            self.section = None;
        }
    }
}

struct DocumentBuilder {
    frames: Vec<Frame>,
    inline: Option<(InlineKind, InlineBuilder)>,
    code: Option<(Option<String>, String)>,
    flattened_marker_inserted: bool,
}

impl DocumentBuilder {
    fn new() -> Self {
        Self {
            frames: vec![Frame::Root(Vec::new())],
            inline: None,
            code: None,
            flattened_marker_inserted: false,
        }
    }

    fn parse(source: &str) -> Document {
        let options =
            Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
        let mut builder = Self::new();
        for event in Parser::new_ext(source, options) {
            builder.event(event);
        }
        builder.finish()
    }

    fn event(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(value) => {
                if let Some((_, content)) = &mut self.code {
                    content.push_str(&value);
                } else {
                    self.append_text(&value);
                }
            }
            Event::Code(value) => self.append_styled_text(&value, |style| style.code = true),
            Event::Html(value) | Event::InlineHtml(value) => self.append_html(&value),
            Event::InlineMath(value) => self.append_text(&value),
            Event::DisplayMath(value) => self.push_block(Block::Code {
                language: Some("math".into()),
                content: value.into_string(),
            }),
            Event::FootnoteReference(label) => self.append_text(&format!("[^{label}]")),
            Event::TaskListMarker(checked) => {
                self.append_styled_text(if checked { "[x] " } else { "[ ] " }, |style| {
                    style.task = Some(checked);
                });
            }
            Event::SoftBreak | Event::HardBreak => self.append_text("\n"),
            Event::Rule => self.push_block(Block::Rule),
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => self.begin_inline(InlineKind::Paragraph),
            Tag::Heading { level, .. } => {
                self.begin_inline(InlineKind::Heading(heading_level(level)));
            }
            Tag::CodeBlock(kind) => {
                self.flush_inline();
                let language = match kind {
                    CodeBlockKind::Fenced(info) => info
                        .split_whitespace()
                        .next()
                        .filter(|language| !language.is_empty())
                        .map(str::to_owned),
                    CodeBlockKind::Indented => None,
                };
                self.code = Some((language, String::new()));
            }
            Tag::BlockQuote(_) => {
                self.push_container(FlatKind::Quote, || Frame::Quote(Vec::new()));
            }
            Tag::List(start) => self.push_container(FlatKind::List, || Frame::List {
                start,
                items: Vec::new(),
            }),
            Tag::Item => self.push_container(FlatKind::Item, || Frame::Item(Vec::new())),
            Tag::Table(alignments) => {
                self.flush_inline();
                self.frames
                    .push(Frame::Table(TableBuilder::new(alignments)));
            }
            Tag::TableHead => self.set_table_section(TableSection::Header),
            Tag::TableRow => self.set_table_section(TableSection::Body),
            Tag::TableCell => self.begin_inline(InlineKind::TableCell),
            Tag::Strong => self.push_mark(Mark::Strong),
            Tag::Emphasis => self.push_mark(Mark::Emphasis),
            Tag::Strikethrough => self.push_mark(Mark::Strike),
            Tag::Link { dest_url, .. } => self.push_mark(Mark::Link(dest_url.into_string())),
            Tag::Image { .. } => self.push_mark(Mark::Image),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => self.flush_inline(),
            TagEnd::Heading(_) => self.flush_inline(),
            TagEnd::CodeBlock => {
                if let Some((language, content)) = self.code.take() {
                    self.push_block(Block::Code { language, content });
                }
            }
            TagEnd::BlockQuote(_) => self.pop_container(FlatKind::Quote),
            TagEnd::List(_) => self.pop_container(FlatKind::List),
            TagEnd::Item => self.pop_container(FlatKind::Item),
            TagEnd::TableHead => self.finish_table_section(TableSection::Header),
            TagEnd::TableRow => self.finish_table_section(TableSection::Body),
            TagEnd::TableCell => self.flush_inline(),
            TagEnd::Table => self.finish_table(),
            TagEnd::Strong => self.pop_mark(|mark| matches!(mark, Mark::Strong)),
            TagEnd::Emphasis => self.pop_mark(|mark| matches!(mark, Mark::Emphasis)),
            TagEnd::Strikethrough => self.pop_mark(|mark| matches!(mark, Mark::Strike)),
            TagEnd::Link => self.pop_mark(|mark| matches!(mark, Mark::Link(_))),
            TagEnd::Image => self.pop_mark(|mark| matches!(mark, Mark::Image)),
            _ => {}
        }
    }

    fn push_container(&mut self, kind: FlatKind, make_frame: impl FnOnce() -> Frame) {
        self.flush_inline();
        let depth = self
            .frames
            .iter()
            .filter(|frame| matches!(frame, Frame::Quote(_) | Frame::List { .. } | Frame::Item(_)))
            .count();
        if depth >= MAX_CONTAINER_DEPTH {
            if !self.flattened_marker_inserted {
                self.flattened_marker_inserted = true;
                self.push_block(Block::Literal(
                    "Deeper Markdown nesting is shown without additional indentation.".into(),
                ));
            }
            self.frames.push(Frame::Flat(kind));
        } else {
            self.frames.push(make_frame());
        }
    }

    fn pop_container(&mut self, kind: FlatKind) {
        let Some(frame) = self.frames.pop() else {
            return;
        };
        match (kind, frame) {
            (_, Frame::Flat(flat_kind)) if flat_kind == kind => {}
            (FlatKind::Quote, Frame::Quote(blocks)) => self.push_block(Block::Quote(blocks)),
            (FlatKind::List, Frame::List { start, items }) => {
                self.push_block(Block::List { start, items });
            }
            (FlatKind::Item, Frame::Item(blocks)) => {
                if let Some(Frame::List { items, .. }) = self
                    .frames
                    .iter_mut()
                    .rev()
                    .find(|frame| matches!(frame, Frame::List { .. }))
                {
                    items.push(blocks);
                } else {
                    for block in blocks {
                        self.push_block(block);
                    }
                }
            }
            (_, frame) => self.frames.push(frame),
        }
    }

    fn begin_inline(&mut self, kind: InlineKind) {
        self.flush_inline();
        self.inline = Some((kind, InlineBuilder::default()));
    }

    fn push_mark(&mut self, mark: Mark) {
        if let Some((_, inline)) = &mut self.inline {
            inline.marks.push(mark);
        }
    }

    fn pop_mark(&mut self, matches_mark: impl Fn(&Mark) -> bool) {
        if let Some((_, inline)) = &mut self.inline
            && let Some(index) = inline.marks.iter().rposition(matches_mark)
        {
            inline.marks.remove(index);
        }
    }

    fn append_styled_text(&mut self, value: &str, update: impl FnOnce(&mut RunStyle)) {
        if let Some((_, inline)) = &mut self.inline {
            let mut style = inline.current_style();
            update(&mut style);
            inline.push(value, style);
        } else {
            self.append_text(value);
        }
    }

    fn append_text(&mut self, value: &str) {
        if let Some((_, inline)) = &mut self.inline {
            let style = inline.current_style();
            if style.link.is_some() || style.code || style.image_alt {
                inline.push(value, style);
            } else {
                inline.push_autolinks(value, style);
            }
        } else if !value.is_empty() {
            self.push_block(Block::Literal(value.to_owned()));
        }
    }

    fn append_html(&mut self, value: &str) {
        if self.inline.is_some() {
            self.append_text(value);
        } else if !value.is_empty() {
            self.push_block(Block::Literal(value.to_owned()));
        }
    }

    fn flush_inline(&mut self) {
        let Some((kind, builder)) = self.inline.take() else {
            return;
        };
        let content = builder.finish();
        match kind {
            InlineKind::Paragraph => self.push_block(Block::Paragraph(content)),
            InlineKind::Heading(level) => self.push_block(Block::Heading { level, content }),
            InlineKind::TableCell => {
                if let Some(Frame::Table(table)) = self
                    .frames
                    .iter_mut()
                    .rev()
                    .find(|frame| matches!(frame, Frame::Table(_)))
                {
                    table.current_row.push(content);
                } else {
                    self.push_block(Block::Paragraph(content));
                }
            }
        }
    }

    fn set_table_section(&mut self, section: TableSection) {
        if let Some(Frame::Table(table)) = self
            .frames
            .iter_mut()
            .rev()
            .find(|frame| matches!(frame, Frame::Table(_)))
        {
            table.section = Some(section);
            table.current_row.clear();
        }
    }

    fn finish_table_section(&mut self, section: TableSection) {
        if let Some(Frame::Table(table)) = self
            .frames
            .iter_mut()
            .rev()
            .find(|frame| matches!(frame, Frame::Table(_)))
        {
            table.finish_section(section);
        }
    }

    fn finish_table(&mut self) {
        let Some(Frame::Table(mut table)) = self.frames.pop() else {
            return;
        };
        if let Some(section) = table.section {
            table.finish_section(section);
        }
        self.push_block(Block::Table {
            alignments: table.alignments,
            head: table.head,
            rows: table.rows,
        });
    }

    fn push_block(&mut self, block: Block) {
        if let Some(blocks) = self.frames.iter_mut().rev().find_map(|frame| match frame {
            Frame::Root(blocks) | Frame::Quote(blocks) | Frame::Item(blocks) => Some(blocks),
            _ => None,
        }) {
            blocks.push(block);
        }
    }

    fn finish(mut self) -> Document {
        self.flush_inline();
        if let Some((language, content)) = self.code.take() {
            self.push_block(Block::Code { language, content });
        }
        while self.frames.len() > 1 {
            let Some(frame) = self.frames.pop() else {
                break;
            };
            match frame {
                Frame::Quote(blocks) => self.push_block(Block::Quote(blocks)),
                Frame::List { start, items } => self.push_block(Block::List { start, items }),
                Frame::Item(blocks) => {
                    if let Some(Frame::List { items, .. }) = self
                        .frames
                        .iter_mut()
                        .rev()
                        .find(|frame| matches!(frame, Frame::List { .. }))
                    {
                        items.push(blocks);
                    } else {
                        for block in blocks {
                            self.push_block(block);
                        }
                    }
                }
                Frame::Table(table) => self.push_block(Block::Table {
                    alignments: table.alignments,
                    head: table.head,
                    rows: table.rows,
                }),
                Frame::Flat(_) | Frame::Root(_) => {}
            }
        }
        match self.frames.pop() {
            Some(Frame::Root(blocks)) => Document { blocks },
            _ => Document { blocks: Vec::new() },
        }
    }
}

impl InlineBuilder {
    fn current_style(&self) -> RunStyle {
        let mut style = RunStyle::default();
        for mark in &self.marks {
            match mark {
                Mark::Strong => style.strong = true,
                Mark::Emphasis => style.emphasis = true,
                Mark::Strike => style.strike = true,
                Mark::Link(url) => style.link = Some(url.clone()),
                Mark::Image => style.image_alt = true,
            }
        }
        style
    }

    fn push(&mut self, value: &str, style: RunStyle) {
        if value.is_empty() {
            return;
        }
        if let Some(last) = self.inline.runs.last_mut()
            && last.style == style
        {
            last.text.push_str(value);
        } else {
            self.inline.runs.push(InlineRun {
                text: value.to_owned(),
                style,
            });
        }
    }

    fn push_autolinks(&mut self, value: &str, style: RunStyle) {
        let mut cursor = 0;
        while let Some((start, kind)) = next_autolink(value, cursor) {
            let (end, skip_len) = match kind {
                AutolinkKind::Email { end } => (end, 1),
                AutolinkKind::Url { prefix_len, .. } => {
                    let tail = &value[start..];
                    let token_end = tail
                        .find(|character: char| {
                            character.is_whitespace()
                                || matches!(character, '<' | '>' | '"' | '\'' | '`')
                        })
                        .map_or(value.len(), |offset| start + offset);
                    let mut end = token_end;
                    while end > start {
                        let Some(character) = value[..end].chars().next_back() else {
                            break;
                        };
                        if !matches!(
                            character,
                            '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}'
                        ) {
                            break;
                        }
                        end -= character.len_utf8();
                    }
                    (end, prefix_len)
                }
            };
            if end <= start {
                cursor = start + skip_len;
                continue;
            }

            let visible = &value[start..end];
            let destination = match kind {
                AutolinkKind::Url { www: true, .. } => format!("http://{visible}"),
                AutolinkKind::Url { www: false, .. } => visible.to_owned(),
                AutolinkKind::Email { .. } => format!("mailto:{visible}"),
            };
            if safe_markdown_href(&destination).is_none() {
                cursor = start + skip_len;
                continue;
            }

            self.push(&value[cursor..start], style.clone());
            let mut link_style = style.clone();
            link_style.link = Some(destination);
            self.push(visible, link_style);
            cursor = end;
        }
        self.push(&value[cursor..], style);
    }

    fn finish(self) -> Inline {
        self.inline
    }
}

fn next_autolink(source: &str, start: usize) -> Option<(usize, AutolinkKind)> {
    for (offset, _) in source.get(start..)?.char_indices() {
        let index = start + offset;
        let previous = source[..index].chars().next_back();
        if previous
            .is_some_and(|character| character.is_alphanumeric() || matches!(character, '_' | '@'))
        {
            continue;
        }
        let suffix = &source[index..];
        for (prefix, is_www) in [("https://", false), ("http://", false), ("www.", true)] {
            if suffix
                .get(..prefix.len())
                .is_some_and(|value| value.eq_ignore_ascii_case(prefix))
            {
                return Some((
                    index,
                    AutolinkKind::Url {
                        prefix_len: prefix.len(),
                        www: is_www,
                    },
                ));
            }
        }
        if previous.is_none_or(|character| {
            !character.is_alphanumeric()
                && character != '@'
                && (!character.is_ascii() || !email_local_byte(character as u8))
        }) && let Some(end) = bare_email_end(source, index)
        {
            return Some((index, AutolinkKind::Email { end }));
        }
    }
    None
}

fn email_local_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(
            byte,
            b'.' | b'!'
                | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'/'
                | b'='
                | b'?'
                | b'^'
                | b'_'
                | b'`'
                | b'{'
                | b'|'
                | b'}'
                | b'~'
                | b'-'
        )
}

fn bare_email_end(source: &str, start: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut at = start;
    while bytes.get(at).is_some_and(|byte| email_local_byte(*byte)) {
        at += 1;
    }
    if at == start || bytes.get(at) != Some(&b'@') {
        return None;
    }

    let local = source.get(start..at)?;
    if local.len() > 64 || local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return None;
    }

    let domain_start = at + 1;
    let mut end = domain_start;
    while bytes
        .get(end)
        .is_some_and(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
    {
        end += 1;
    }
    while end > domain_start && matches!(bytes[end - 1], b'.' | b'-') {
        end -= 1;
    }
    let domain = source.get(domain_start..end)?;
    if domain.len() > 253 {
        return None;
    }
    let labels: Vec<_> = domain.split('.').collect();
    if labels.len() < 2
        || labels.last().is_none_or(|label| label.len() < 2)
        || labels.iter().any(|label| {
            label.is_empty()
                || label.len() > 63
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
    {
        return None;
    }
    Some(end)
}

fn heading_level(level: pulldown_cmark::HeadingLevel) -> u8 {
    match level {
        pulldown_cmark::HeadingLevel::H1 => 1,
        pulldown_cmark::HeadingLevel::H2 => 2,
        pulldown_cmark::HeadingLevel::H3 => 3,
        pulldown_cmark::HeadingLevel::H4 => 4,
        pulldown_cmark::HeadingLevel::H5 => 5,
        pulldown_cmark::HeadingLevel::H6 => 6,
    }
}

impl Inline {
    fn plain_text(&self) -> String {
        self.runs.iter().map(|run| run.text.as_str()).collect()
    }
}

pub(crate) fn first_safe_link_focus_key(source: &str) -> Option<String> {
    let document = DocumentBuilder::parse(source);
    let mut link_index = 0;
    first_safe_link_in_blocks(&document.blocks, &mut link_index)
}

fn first_safe_link_in_blocks(blocks: &[Block], link_index: &mut usize) -> Option<String> {
    for block in blocks {
        let found = match block {
            Block::Paragraph(inline)
            | Block::Heading {
                content: inline, ..
            } => first_safe_link_in_inline(inline, link_index),
            Block::List { items, .. } => items
                .iter()
                .find_map(|item| first_safe_link_in_blocks(item, link_index)),
            Block::Quote(children) => first_safe_link_in_blocks(children, link_index),
            Block::Table { head, rows, .. } => head
                .iter()
                .chain(rows.iter().flatten())
                .find_map(|inline| first_safe_link_in_inline(inline, link_index)),
            Block::Code { .. } | Block::Rule | Block::Literal(_) => None,
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

fn first_safe_link_in_inline(inline: &Inline, link_index: &mut usize) -> Option<String> {
    for run in &inline.runs {
        let Some(destination) = run.style.link.as_deref() else {
            continue;
        };
        let index = *link_index;
        *link_index = (*link_index).saturating_add(1);
        if safe_markdown_href(destination).is_some() {
            return Some(format!("preview-markdown-link-{index}-text"));
        }
    }
    None
}

impl Block {
    fn plain_text(&self) -> String {
        match self {
            Self::Paragraph(inline)
            | Self::Heading {
                content: inline, ..
            } => inline.plain_text(),
            Self::Code { content, .. } | Self::Literal(content) => content.clone(),
            Self::Rule => "Horizontal rule".into(),
            Self::Quote(blocks) => blocks
                .iter()
                .map(Self::plain_text)
                .collect::<Vec<_>>()
                .join("\n"),
            Self::List { items, .. } => items
                .iter()
                .map(|blocks| {
                    blocks
                        .iter()
                        .map(Self::plain_text)
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Self::Table { head, rows, .. } => head
                .iter()
                .chain(rows.iter().flatten())
                .map(Inline::plain_text)
                .collect::<Vec<_>>()
                .join("\t"),
        }
    }
}

#[derive(Default)]
struct RenderIds {
    paragraph: usize,
    heading: usize,
    code_block: usize,
    list: usize,
    list_item: usize,
    quote: usize,
    table: usize,
    rule: usize,
    literal: usize,
    plain_run: usize,
    strong_run: usize,
    emphasis_run: usize,
    code_run: usize,
    link_run: usize,
    strike_run: usize,
    image_run: usize,
    task_run: usize,
}

impl RenderIds {
    fn take(counter: &mut usize, prefix: &str) -> String {
        let index = *counter;
        *counter = counter.saturating_add(1);
        format!("preview-markdown-{prefix}-{index}")
    }

    fn run_key(&mut self, style: &RunStyle) -> String {
        if style.task.is_some() {
            Self::take(&mut self.task_run, "task")
        } else if style.image_alt {
            Self::take(&mut self.image_run, "image-alt")
        } else if style.link.is_some() {
            Self::take(&mut self.link_run, "link")
        } else if style.code {
            Self::take(&mut self.code_run, "code")
        } else if style.strong {
            Self::take(&mut self.strong_run, "strong")
        } else if style.emphasis {
            Self::take(&mut self.emphasis_run, "emphasis")
        } else if style.strike {
            Self::take(&mut self.strike_run, "strike")
        } else {
            Self::take(&mut self.plain_run, "text-run")
        }
    }
}

pub(crate) fn render_preview(source: &str, colors: MarkdownColors) -> El {
    let document = DocumentBuilder::parse(source);
    let mut ids = RenderIds::default();
    render_blocks(&document.blocks, &mut ids, colors, 0)
        .key("preview-rendered-content")
        .role("document")
        .label("Rendered Markdown preview")
        .w_full()
        .gap(8.0)
}

fn render_blocks(
    blocks: &[Block],
    ids: &mut RenderIds,
    colors: MarkdownColors,
    depth: usize,
) -> El {
    let mut container = col().w_full().gap(8.0);
    for block in blocks {
        container = container.child(render_block(block, ids, colors, depth));
    }
    container
}

fn render_block(block: &Block, ids: &mut RenderIds, colors: MarkdownColors, depth: usize) -> El {
    match block {
        Block::Paragraph(content) => {
            let key = RenderIds::take(&mut ids.paragraph, "paragraph");
            render_inline(content, type_::BODY, ids, colors)
                .key(key)
                .role("paragraph")
                .label(content.plain_text())
                .w_full()
        }
        Block::Heading { level, content } => {
            let key = RenderIds::take(&mut ids.heading, "heading");
            let size = match level {
                1 => 20.0,
                2 => 18.0,
                3 => 16.0,
                4 => 15.0,
                _ => 14.0,
            };
            render_inline(content, TextStyle::new(size, 700.0), ids, colors)
                .key(key)
                .role("heading")
                .level(u32::from(*level))
                .label(content.plain_text())
                .w_full()
        }
        Block::Code { language, content } => {
            let key = RenderIds::take(&mut ids.code_block, "codeblock");
            let text_key = format!("{key}-text");
            let mut block = col()
                .key(key)
                .role("code")
                .label(content.clone())
                .w_full()
                .px(8.0)
                .py(6.0)
                .gap(2.0)
                .fill(colors.card.alpha(0.75))
                .border(1.0, colors.separator)
                .child(
                    text(content.clone())
                        .key(text_key)
                        .role("text")
                        .label(content.clone())
                        .font(type_::BODY.mono())
                        .color(colors.text)
                        .w_full()
                        .wrap(),
                );
            if let Some(language) = language {
                block = block.description(format!("Code block, {language}"));
            }
            block
        }
        Block::List { start, items } => {
            let list_key = RenderIds::take(&mut ids.list, "list");
            let list_label = if start.is_some() {
                "Ordered Markdown list"
            } else {
                "Unordered Markdown list"
            };
            let mut list = col()
                .key(list_key)
                .role("list")
                .label(list_label)
                .w_full()
                .gap(4.0);
            for (index, blocks) in items.iter().enumerate() {
                let item_key = RenderIds::take(&mut ids.list_item, "listitem");
                let marker_key = format!("{item_key}-marker");
                let marker = match start {
                    Some(start) => format!("{}.", start.saturating_add(index as u64)),
                    None => "•".into(),
                };
                let label = blocks
                    .iter()
                    .map(Block::plain_text)
                    .collect::<Vec<_>>()
                    .join(" ");
                let mut item = row()
                    .key(item_key)
                    .role("listitem")
                    .label(label)
                    .w_full()
                    .gap(6.0)
                    .child(
                        text(marker)
                            .key(marker_key)
                            .role("listmarker")
                            .font(type_::BODY)
                            .color(colors.secondary),
                    );
                let content = render_blocks(blocks, ids, colors, depth + 1)
                    .grow(1.0)
                    .min_w(0.0);
                item = item.child(content);
                list = list.child(item);
            }
            list
        }
        Block::Quote(blocks) => {
            let key = RenderIds::take(&mut ids.quote, "quote");
            let label = blocks
                .iter()
                .map(Block::plain_text)
                .collect::<Vec<_>>()
                .join("\n");
            render_blocks(blocks, ids, colors, depth + 1)
                .key(key)
                .role("blockquote")
                .label(label)
                .w_full()
                .pl(8.0)
                .border_sides([0.0, 0.0, 0.0, 2.0], colors.accent)
        }
        Block::Table {
            alignments,
            head,
            rows,
        } => render_table(alignments, head, rows, ids, colors),
        Block::Rule => {
            let key = RenderIds::take(&mut ids.rule, "rule");
            rule(1.0, colors.separator).key(key).w_full()
        }
        Block::Literal(content) => {
            let key = RenderIds::take(&mut ids.literal, "literal");
            text(content.clone())
                .key(key)
                .role("text")
                .label(content.clone())
                .font(type_::BODY)
                .color(colors.secondary)
                .w_full()
                .wrap()
        }
    }
}

fn render_table(
    alignments: &[CellAlignment],
    head: &[Inline],
    rows: &[Vec<Inline>],
    ids: &mut RenderIds,
    colors: MarkdownColors,
) -> El {
    let key = RenderIds::take(&mut ids.table, "table");
    let mut table = col()
        .key(key)
        .role("table")
        .label("Markdown table")
        .w_full()
        .fill(colors.card.alpha(0.4))
        .border(1.0, colors.separator);
    if !head.is_empty() {
        table = table.child(render_table_row(head, alignments, true, ids, colors));
    }
    for row in rows {
        table = table.child(render_table_row(row, alignments, false, ids, colors));
    }
    table
}

fn render_table_row(
    cells: &[Inline],
    alignments: &[CellAlignment],
    header: bool,
    ids: &mut RenderIds,
    colors: MarkdownColors,
) -> El {
    let row_key = RenderIds::take(&mut ids.table, "table-row");
    let label = cells
        .iter()
        .map(Inline::plain_text)
        .collect::<Vec<_>>()
        .join(" | ");
    let mut row_view = row()
        .key(row_key)
        .role("row")
        .label(label)
        .w_full()
        .border_sides([0.0, 0.0, 1.0, 0.0], colors.separator);
    for (index, cell) in cells.iter().enumerate() {
        let cell_key = RenderIds::take(&mut ids.table, "table-cell");
        let cell_label = cell.plain_text();
        let font = if header {
            TextStyle::new(type_::BODY.size, 600.0)
        } else {
            type_::BODY
        };
        let alignment = alignments.get(index).copied().unwrap_or_default();
        let alignment = match alignment {
            CellAlignment::Left => rune::Align::Start,
            CellAlignment::Center => rune::Align::Center,
            CellAlignment::Right => rune::Align::End,
        };
        let rendered_cell = render_inline(cell, font, ids, colors)
            .key(cell_key)
            .role("cell")
            .label(cell_label)
            .grow(1.0)
            .min_w(0.0)
            .px(6.0)
            .py(4.0);
        let rendered_cell = match alignment {
            rune::Align::Start => rendered_cell,
            rune::Align::Center => rendered_cell.justify_center(),
            rune::Align::End => rendered_cell.justify_end(),
        };
        row_view = row_view.child(rendered_cell);
    }
    row_view
}

fn render_inline(
    inline: &Inline,
    base_font: TextStyle,
    ids: &mut RenderIds,
    colors: MarkdownColors,
) -> El {
    let mut line = row().w_full().min_w(0.0).flex_wrap().gap(0.0);
    for run in &inline.runs {
        let key = ids.run_key(&run.style);
        let safe_link = run.style.link.as_deref().and_then(safe_markdown_href);
        let element_key = if safe_link.is_some() {
            format!("{key}-text")
        } else {
            key.clone()
        };
        let mut font = base_font;
        if run.style.strong {
            font.weight = font.weight.max(600.0);
        }
        if run.style.emphasis {
            font.italic = true;
        }
        if run.style.code {
            font.family = rune::Family::Mono;
        }
        let role = if run.style.task.is_some() {
            "checkbox"
        } else {
            "text"
        };
        let color = if run.style.link.is_some() {
            colors.accent
        } else if run.style.image_alt || run.style.task.is_some() {
            colors.secondary
        } else {
            colors.text
        };
        let mut rendered = text(run.text.clone())
            .key(element_key)
            .role(role)
            .label(run.text.clone())
            .font(font)
            .color(color)
            .wrap();
        if run.style.code {
            rendered = rendered.fill(colors.card.alpha(0.8)).px(3.0).py(1.0);
        }
        if run.style.strike {
            rendered = rendered.strike(0, run.text.len(), Some(colors.secondary));
        }
        if let Some(checked) = run.style.task {
            rendered = rendered.checked(checked).disabled(true);
        }
        if run.style.link.is_some() {
            rendered =
                rendered.spans([rune::Span::new(0, run.text.len()).underline(colors.accent)]);
            if let Some(safe_destination) = &safe_link {
                let destination = safe_destination.clone();
                let keyboard_destination = destination.clone();
                rendered = rendered
                    .link(
                        rune::Link::new(0..run.text.len(), key)
                            .label(format!("{} ({safe_destination})", run.text)),
                    )
                    .on_link(
                        move |_: &mut crate::shell::BrowserState, _: &str, tx: &mut rune::Tx| {
                            let _ = tx.open_url(&destination);
                        },
                    )
                    .on_key(
                        move |_: &mut crate::shell::BrowserState,
                              event: &rune::KeyEvent,
                              tx: &mut rune::Tx| {
                            if event.key == rune::Key::Enter
                                || event.key == rune::Key::Text(" ".into())
                            {
                                let _ = tx.open_url(&keyboard_destination);
                                true
                            } else {
                                false
                            }
                        },
                    );
            }
        }
        let style_description = if run.style.strong && run.style.emphasis {
            Some("Strong and emphasized text")
        } else if run.style.strong {
            Some("Strong text")
        } else if run.style.emphasis {
            Some("Emphasized text")
        } else if run.style.code {
            Some("Inline code")
        } else if run.style.strike {
            Some("Strikethrough text")
        } else if run.style.image_alt {
            Some("Image alternative text; image content is not loaded")
        } else if run.style.task.is_some() {
            Some("Read-only Markdown task marker")
        } else {
            None
        };
        let description = match (
            run.style.link.as_deref(),
            safe_link.as_deref(),
            style_description,
        ) {
            (Some(_), Some(safe_destination), Some(style)) => {
                Some(format!("{style}; link destination: {safe_destination}"))
            }
            (Some(_), Some(safe_destination), None) => {
                Some(format!("Link destination: {safe_destination}"))
            }
            (Some(destination), None, _) => {
                Some(format!("Blocked link destination: {destination}"))
            }
            (_, _, Some(style)) => Some(style.to_owned()),
            _ => None,
        };
        if let Some(description) = description {
            rendered = rendered.description(description);
        }
        line = line.child(rendered);
    }
    line
}

fn safe_markdown_href(destination: &str) -> Option<String> {
    let destination = destination.trim();
    if destination.is_empty()
        || destination.len() > 8192
        || destination.chars().any(|character| {
            character.is_whitespace()
                || character.is_control()
                || matches!(
                    character,
                    '\\' | '"' | '<' | '>' | '`' | '^' | '{' | '|' | '}'
                )
        })
        || invalid_percent_escape(destination.as_bytes())
    {
        return None;
    }

    let (scheme, remainder) = destination.split_once(':')?;
    let scheme = scheme.to_ascii_lowercase();
    match scheme.as_str() {
        "http" | "https" => {
            let remainder = remainder.trim_start_matches('/');
            let authority_end = remainder.find(['/', '?', '#']).unwrap_or(remainder.len());
            let authority = &remainder[..authority_end];
            if !valid_markdown_authority(authority) {
                return None;
            }
            let suffix = &remainder[authority_end..];
            let path_separator = if suffix.starts_with('/') { "" } else { "/" };
            Some(format!("{scheme}://{authority}{path_separator}{suffix}"))
        }
        "mailto" if !remainder.is_empty() && !remainder.starts_with("//") => {
            Some(format!("mailto:{remainder}"))
        }
        _ => None,
    }
}

fn valid_markdown_authority(authority: &str) -> bool {
    let (userinfo, host_port) = match authority.rsplit_once('@') {
        Some((userinfo, host_port)) => (Some(userinfo), host_port),
        None => (None, authority),
    };
    if userinfo.is_some_and(|value| value.is_empty() || value.contains(['[', ']', '@'])) {
        return false;
    }

    let port = if let Some(rest) = host_port.strip_prefix('[') {
        let Some((ipv6, port)) = rest.split_once(']') else {
            return false;
        };
        if ipv6.len() < 2
            || !ipv6.contains(':')
            || ipv6.starts_with('.')
            || ipv6.contains("..")
            || !ipv6
                .chars()
                .all(|character| character.is_ascii_hexdigit() || matches!(character, ':' | '.'))
            || (!port.is_empty() && !port.starts_with(':'))
        {
            return false;
        }
        port.strip_prefix(':')
    } else {
        if host_port.contains(['[', ']']) {
            return false;
        }
        let (host, port) = match host_port.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (host_port, None),
        };
        if host.is_empty() || host.starts_with('.') || host.contains("..") || host.contains('%') {
            return false;
        }
        port
    };
    port.is_none_or(|port| !port.is_empty() && port.parse::<u16>().is_ok())
}

fn invalid_percent_escape(bytes: &[u8]) -> bool {
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let (Some(&high), Some(&low)) = (bytes.get(index + 1), bytes.get(index + 2)) else {
                return true;
            };
            if !high.is_ascii_hexdigit()
                || !low.is_ascii_hexdigit()
                || (high == b'0' && low == b'0')
            {
                return true;
            }
            index += 3;
        } else {
            index += 1;
        }
    }
    false
}
