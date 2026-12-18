//! Native Markdown parser, Pango inline renderer, interactive GTK4 block canvas,
//! and subtle live-syntax highlighting for the Markdown editor.

use gtk::prelude::*;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading {
        level: u8,
        text: String,
    },
    Paragraph(String),
    CodeBlock {
        lang: String,
        code: String,
    },
    Quote(String),
    Rule,
    Bullet {
        text: String,
        ordered: Option<usize>,
    },
    Checklist {
        line: usize,
        checked: bool,
        text: String,
    },
    Image {
        alt: String,
        src: String,
    },
}

pub fn parse_blocks(input: &str) -> Vec<Block> {
    let lines: Vec<&str> = input.lines().collect();
    let mut blocks = Vec::new();
    let mut i = 0usize;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // Fenced code block
        if let Some(rest) = trimmed.strip_prefix("```") {
            let lang = rest.trim().to_string();
            i += 1;
            let mut code_lines = Vec::new();
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                code_lines.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
            blocks.push(Block::CodeBlock {
                lang,
                code: code_lines.join("\n"),
            });
            continue;
        }

        // Horizontal rule
        if is_rule(trimmed) {
            blocks.push(Block::Rule);
            i += 1;
            continue;
        }

        // Heading (# .. ####)
        if let Some((level, text)) = parse_heading(trimmed) {
            blocks.push(Block::Heading {
                level,
                text: text.to_string(),
            });
            i += 1;
            continue;
        }

        // Standalone image: ![alt](src)
        if let Some((alt, src)) = parse_image_line(trimmed) {
            blocks.push(Block::Image { alt, src });
            i += 1;
            continue;
        }

        // Blockquote
        if trimmed.starts_with('>') {
            let mut quote_lines = Vec::new();
            while i < lines.len() {
                let q = lines[i].trim();
                if let Some(rest) = q.strip_prefix('>') {
                    quote_lines.push(rest.trim_start());
                    i += 1;
                } else {
                    break;
                }
            }
            blocks.push(Block::Quote(quote_lines.join("\n")));
            continue;
        }

        // Checklist item: - [ ] or - [x] or * [ ]
        if let Some((checked, text)) = parse_checklist(trimmed) {
            blocks.push(Block::Checklist {
                line: i,
                checked,
                text: text.to_string(),
            });
            i += 1;
            continue;
        }

        // Unordered bullet
        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("• "))
        {
            blocks.push(Block::Bullet {
                text: rest.to_string(),
                ordered: None,
            });
            i += 1;
            continue;
        }

        // Ordered list item: 1. text
        if let Some((num, rest)) = parse_ordered_item(trimmed) {
            blocks.push(Block::Bullet {
                text: rest.to_string(),
                ordered: Some(num),
            });
            i += 1;
            continue;
        }

        // Paragraph (group consecutive plain text lines)
        let mut para = vec![line.trim_end()];
        i += 1;
        while i < lines.len() {
            let next = lines[i].trim();
            if next.is_empty()
                || next.starts_with("```")
                || is_rule(next)
                || parse_heading(next).is_some()
                || parse_image_line(next).is_some()
                || next.starts_with('>')
                || parse_checklist(next).is_some()
                || next.starts_with("- ")
                || next.starts_with("* ")
                || parse_ordered_item(next).is_some()
            {
                break;
            }
            para.push(lines[i].trim_end());
            i += 1;
        }
        blocks.push(Block::Paragraph(para.join("\n")));
    }

    blocks
}

fn is_rule(trimmed: &str) -> bool {
    if trimmed.len() < 3 {
        return false;
    }
    let first = trimmed.chars().next().unwrap_or(' ');
    matches!(first, '-' | '*' | '_')
        && trimmed.chars().all(|c| c == first || c == ' ')
        && trimmed.chars().filter(|&c| c == first).count() >= 3
}

fn parse_heading(trimmed: &str) -> Option<(u8, &str)> {
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    if (1..=4).contains(&hashes) {
        let rest = &trimmed[hashes..];
        if let Some(text) = rest.strip_prefix(' ') {
            return Some((hashes as u8, text.trim()));
        }
    }
    None
}

fn parse_checklist(trimmed: &str) -> Option<(bool, &str)> {
    let rest = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))?;
    if let Some(text) = rest.strip_prefix("[ ] ") {
        Some((false, text))
    } else if let Some(text) = rest
        .strip_prefix("[x] ")
        .or_else(|| rest.strip_prefix("[X] "))
    {
        Some((true, text))
    } else if rest == "[ ]" {
        Some((false, ""))
    } else if rest == "[x]" || rest == "[X]" {
        Some((true, ""))
    } else {
        None
    }
}

fn parse_ordered_item(trimmed: &str) -> Option<(usize, &str)> {
    let dot = trimmed.find(". ")?;
    let num_part = &trimmed[..dot];
    if num_part.is_empty() || num_part.len() > 4 || !num_part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let num = num_part.parse::<usize>().ok()?;
    Some((num, &trimmed[dot + 2..]))
}

pub fn parse_image_line(trimmed: &str) -> Option<(String, String)> {
    if !trimmed.starts_with("![") || !trimmed.ends_with(')') {
        return None;
    }
    let mid = trimmed.find("](")?;
    let alt = trimmed[2..mid].to_string();
    let src = trimmed[mid + 2..trimmed.len() - 1].trim().to_string();
    if src.is_empty() || src.contains(')') {
        return None;
    }
    Some((alt, src))
}

pub fn extract_images(markdown: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in markdown.lines() {
        let trimmed = line.trim();
        if let Some(img) = parse_image_line(trimmed) {
            out.push(img);
        }
    }
    out
}

pub fn toggle_checklist_line(markdown: &str, line_idx: usize) -> String {
    let mut lines: Vec<String> = markdown.lines().map(str::to_string).collect();
    if let Some(line) = lines.get_mut(line_idx) {
        if let Some(pos) = line.find("[ ]") {
            line.replace_range(pos..pos + 3, "[x]");
        } else if let Some(pos) = line.find("[x]").or_else(|| line.find("[X]")) {
            line.replace_range(pos..pos + 3, "[ ]");
        }
    }
    let mut result = lines.join("\n");
    if markdown.ends_with('\n') && !result.ends_with('\n') {
        result.push('\n');
    }
    result
}

pub fn plain_snippet(markdown: &str, max_chars: usize) -> String {
    let mut parts = Vec::new();
    for line in markdown.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("```") || is_rule(trimmed) {
            continue;
        }
        if parse_image_line(trimmed).is_some() {
            continue;
        }
        let cleaned = trimmed
            .trim_start_matches('#')
            .trim_start_matches('>')
            .trim_start()
            .trim_start_matches("- [ ] ")
            .trim_start_matches("- [x] ")
            .trim_start_matches("- [X] ")
            .trim_start_matches("- ")
            .trim_start_matches("* ")
            .replace("**", "")
            .replace("__", "")
            .replace("~~", "")
            .replace('*', "")
            .replace("[[", "")
            .replace("]]", "")
            .replace('`', "");
        let cleaned = cleaned.trim();
        if !cleaned.is_empty() {
            parts.push(cleaned.to_string());
        }
        if parts.iter().map(|p| p.len()).sum::<usize>() > max_chars + 40 {
            break;
        }
    }
    let joined = parts.join(" · ");
    if joined.chars().count() <= max_chars {
        joined
    } else {
        let mut s: String = joined.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

pub fn resolve_asset_path(src: &str) -> Option<PathBuf> {
    let src = src.trim();
    if src.is_empty() {
        return None;
    }
    if let Some(rel) = src.strip_prefix("assets/") {
        let rel_path = Path::new(rel);
        if rel_path.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        }) {
            return None;
        }
        let candidate = saturn_core::data_dir().join("assets").join(rel_path);
        return candidate.is_file().then_some(candidate);
    }
    let path = PathBuf::from(src);
    if path.is_absolute() && path.is_file() {
        return Some(path);
    }
    None
}

fn escape_pango(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Convert inline Markdown (`**bold**`, `*italic*`, `` `code` ``, `~~strike~~`,
/// `[label](url)`, `[[Wiki]]`, `#tag`) into safe Pango markup.
pub fn inline_to_pango(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len() + 32);
    let mut i = 0usize;

    while i < bytes.len() {
        // Inline code: `...`
        if bytes[i] == b'`' {
            if let Some(end) = input[i + 1..].find('`') {
                let code = &input[i + 1..i + 1 + end];
                out.push_str("<tt><span background=\"#3c3932\" foreground=\"#ece3d2\"> ");
                out.push_str(&escape_pango(code));
                out.push_str(" </span></tt>");
                i += end + 2;
                continue;
            }
        }

        // Bold + Italic: ***...***
        if input[i..].starts_with("***") {
            if let Some(end) = input[i + 3..].find("***") {
                if end > 0 {
                    out.push_str("<b><i>");
                    out.push_str(&inline_to_pango(&input[i + 3..i + 3 + end]));
                    out.push_str("</i></b>");
                    i += end + 6;
                    continue;
                }
            }
        }

        // Bold: **...**
        if input[i..].starts_with("**") {
            if let Some(end) = input[i + 2..].find("**") {
                if end > 0 {
                    out.push_str("<b>");
                    out.push_str(&inline_to_pango(&input[i + 2..i + 2 + end]));
                    out.push_str("</b>");
                    i += end + 4;
                    continue;
                }
            }
        }

        // Strikethrough: ~~...~~
        if input[i..].starts_with("~~") {
            if let Some(end) = input[i + 2..].find("~~") {
                if end > 0 {
                    out.push_str("<span foreground=\"#7d7260\"><s>");
                    out.push_str(&inline_to_pango(&input[i + 2..i + 2 + end]));
                    out.push_str("</s></span>");
                    i += end + 4;
                    continue;
                }
            }
        }

        // Italic: *...* (single asterisk, not followed by space)
        if bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] != b' ' && bytes[i + 1] != b'*' {
            if let Some(end) = input[i + 1..].find('*') {
                if end > 0 && !input[i + 1..i + 1 + end].ends_with(' ') {
                    out.push_str("<i>");
                    out.push_str(&inline_to_pango(&input[i + 1..i + 1 + end]));
                    out.push_str("</i>");
                    i += end + 2;
                    continue;
                }
            }
        }

        // Wiki link: [[Title]]
        if input[i..].starts_with("[[") {
            if let Some(end) = input[i + 2..].find("]]") {
                if end > 0 {
                    let title = &input[i + 2..i + 2 + end];
                    out.push_str("<span foreground=\"#8fb5a8\" underline=\"single\">");
                    out.push_str(&escape_pango(title));
                    out.push_str("</span>");
                    i += end + 4;
                    continue;
                }
            }
        }

        // Link: [label](url)
        if bytes[i] == b'[' {
            if let Some(mid) = input[i + 1..].find("](") {
                let after_mid = i + 1 + mid + 2;
                if let Some(close) = input[after_mid..].find(')') {
                    let label = &input[i + 1..i + 1 + mid];
                    let url = input[after_mid..after_mid + close].trim();
                    if url.starts_with("https://")
                        || url.starts_with("http://")
                        || url.starts_with("mailto:")
                    {
                        out.push_str("<a href=\"");
                        out.push_str(&escape_pango(url));
                        out.push_str("\"><span foreground=\"#d4a94e\">");
                        out.push_str(&escape_pango(label));
                        out.push_str("</span></a>");
                        i = after_mid + close + 1;
                        continue;
                    }
                }
            }
        }

        // Inline hashtag: #word at start or after whitespace
        if bytes[i] == b'#'
            && (i == 0 || bytes[i - 1].is_ascii_whitespace())
            && i + 1 < bytes.len()
            && (bytes[i + 1].is_ascii_alphanumeric() || bytes[i + 1] == b'_')
        {
            let rest = &input[i + 1..];
            let len = rest
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-')
                .count();
            if len > 0 {
                let tag = &input[i..i + 1 + len];
                out.push_str("<span foreground=\"#d4a94e\">");
                out.push_str(&escape_pango(tag));
                out.push_str("</span>");
                i += 1 + len;
                continue;
            }
        }

        // Normal UTF-8 char
        let ch = input[i..].chars().next().unwrap();
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
        i += ch.len_utf8();
    }

    out
}

/// Render Markdown blocks natively into a vertical GTK4 `Box` canvas.
pub fn render_to_box(
    markdown: &str,
    container: &gtk::Box,
    on_toggle_check: Rc<dyn Fn(usize)>,
    on_open_image: Rc<dyn Fn(PathBuf, String)>,
) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }

    let blocks = parse_blocks(markdown);
    if blocks.is_empty() {
        let empty = gtk::Label::new(Some(
            "Empty note — switch to Edit (Ctrl+E) to start writing or paste an image.",
        ));
        empty.add_css_class("md-empty");
        empty.set_xalign(0.0);
        empty.set_wrap(true);
        container.append(&empty);
        return;
    }

    for block in blocks {
        match block {
            Block::Heading { level, text } => {
                let label = gtk::Label::new(None);
                label.set_markup(&inline_to_pango(&text));
                label.set_xalign(0.0);
                label.set_wrap(true);
                label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                label.set_selectable(true);
                label.add_css_class(&format!("md-h{level}"));
                container.append(&label);
            }
            Block::Paragraph(text) => {
                let label = gtk::Label::new(None);
                label.set_markup(&inline_to_pango(&text));
                label.set_xalign(0.0);
                label.set_wrap(true);
                label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                label.set_selectable(true);
                label.add_css_class("md-paragraph");
                container.append(&label);
            }
            Block::CodeBlock { lang, code } => {
                let frame = gtk::Box::new(gtk::Orientation::Vertical, 4);
                frame.add_css_class("md-code-block");
                if !lang.is_empty() {
                    let lang_label = gtk::Label::new(Some(&lang.to_uppercase()));
                    lang_label.add_css_class("md-code-lang");
                    lang_label.set_xalign(0.0);
                    frame.append(&lang_label);
                }
                let code_label = gtk::Label::new(Some(&code));
                code_label.add_css_class("md-code-text");
                code_label.set_xalign(0.0);
                code_label.set_wrap(true);
                code_label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                code_label.set_selectable(true);
                frame.append(&code_label);
                container.append(&frame);
            }
            Block::Quote(text) => {
                let box_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                box_row.add_css_class("md-quote");
                let label = gtk::Label::new(None);
                label.set_markup(&inline_to_pango(&text));
                label.set_xalign(0.0);
                label.set_wrap(true);
                label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                label.set_selectable(true);
                label.add_css_class("md-quote-text");
                box_row.append(&label);
                container.append(&box_row);
            }
            Block::Rule => {
                let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
                sep.add_css_class("md-rule");
                container.append(&sep);
            }
            Block::Bullet { text, ordered } => {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                row.add_css_class("md-list-row");
                let marker_text = match ordered {
                    Some(n) => format!("{n}."),
                    None => "•".to_string(),
                };
                let marker = gtk::Label::new(Some(&marker_text));
                marker.add_css_class("md-list-marker");
                marker.set_valign(gtk::Align::Start);
                let body = gtk::Label::new(None);
                body.set_markup(&inline_to_pango(&text));
                body.set_xalign(0.0);
                body.set_hexpand(true);
                body.set_wrap(true);
                body.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                body.set_selectable(true);
                body.add_css_class("md-paragraph");
                row.append(&marker);
                row.append(&body);
                container.append(&row);
            }
            Block::Checklist {
                line,
                checked,
                text,
            } => {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                row.add_css_class("md-list-row");
                let check = gtk::ToggleButton::with_label("✓");
                check.add_css_class("check-circle");
                check.set_active(checked);
                check.set_valign(gtk::Align::Center);
                check.set_can_focus(false);
                let body = gtk::Label::new(None);
                let markup = inline_to_pango(&text);
                if checked {
                    body.set_markup(&format!(
                        "<span foreground=\"#7d7260\"><s>{markup}</s></span>"
                    ));
                } else {
                    body.set_markup(&markup);
                }
                body.set_xalign(0.0);
                body.set_hexpand(true);
                body.set_wrap(true);
                body.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                body.set_selectable(true);
                body.add_css_class("md-paragraph");
                let cb = Rc::clone(&on_toggle_check);
                check.connect_toggled(move |_| cb(line));
                row.append(&check);
                row.append(&body);
                container.append(&row);
            }
            Block::Image { alt, src } => {
                let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
                card.add_css_class("md-image-card");
                if let Some(path) = resolve_asset_path(&src) {
                    let picture = gtk::Picture::for_filename(&path);
                    picture.set_can_shrink(true);
                    picture.set_content_fit(gtk::ContentFit::Contain);
                    picture.set_size_request(-1, 280);
                    picture.add_css_class("md-image");
                    let click = gtk::GestureClick::new();
                    let open = Rc::clone(&on_open_image);
                    let path_clone = path.clone();
                    let alt_clone = alt.clone();
                    click.connect_released(move |_, _, _, _| {
                        open(path_clone.clone(), alt_clone.clone());
                    });
                    picture.add_controller(click);
                    card.append(&picture);
                    if !alt.is_empty() && alt != "image" {
                        let caption = gtk::Label::new(Some(&alt));
                        caption.add_css_class("md-image-caption");
                        caption.set_xalign(0.0);
                        card.append(&caption);
                    }
                } else {
                    let missing = gtk::Label::new(Some(&format!("Image not found: {src}")));
                    missing.add_css_class("library-meta");
                    missing.set_xalign(0.0);
                    card.append(&missing);
                }
                container.append(&card);
            }
        }
    }
}

/// Apply subtle Obsidian-like live syntax styling to a Markdown `GtkTextBuffer`.
pub fn apply_editor_highlighting(buffer: &gtk::TextBuffer) {
    let table = buffer.tag_table();
    let ensure_tag = |name: &str, configure: &dyn Fn(&gtk::TextTag)| -> gtk::TextTag {
        if let Some(existing) = table.lookup(name) {
            existing
        } else {
            let tag = gtk::TextTag::new(Some(name));
            configure(&tag);
            table.add(&tag);
            tag
        }
    };

    let h1 = ensure_tag("md-h1", &|t| {
        t.set_scale(1.45);
        t.set_weight(700);
        t.set_foreground(Some("#f4ebd9"));
    });
    let h2 = ensure_tag("md-h2", &|t| {
        t.set_scale(1.24);
        t.set_weight(700);
        t.set_foreground(Some("#ece3d2"));
    });
    let h3 = ensure_tag("md-h3", &|t| {
        t.set_scale(1.10);
        t.set_weight(700);
        t.set_foreground(Some("#d4a94e"));
    });
    let quote = ensure_tag("md-quote", &|t| {
        t.set_foreground(Some("#ab9e88"));
        t.set_style(gtk::pango::Style::Italic);
    });
    let code = ensure_tag("md-code", &|t| {
        t.set_family(Some("Fira Code"));
        t.set_foreground(Some("#8fb5a8"));
    });
    let bold = ensure_tag("md-bold", &|t| {
        t.set_weight(700);
    });
    let image = ensure_tag("md-image", &|t| {
        t.set_family(Some("Fira Code"));
        t.set_foreground(Some("#d4a94e"));
    });
    let syntax = ensure_tag("md-syntax", &|t| {
        t.set_foreground(Some("#7d7260"));
    });

    let start = buffer.start_iter();
    let end = buffer.end_iter();
    buffer.remove_all_tags(&start, &end);

    let full = buffer.text(&start, &end, true).to_string();
    let mut in_code = false;
    let mut char_offset = 0i32;

    for raw_line in full.split('\n') {
        let line_chars = raw_line.chars().count() as i32;
        let line_start = buffer.iter_at_offset(char_offset);
        let line_end = buffer.iter_at_offset(char_offset + line_chars);
        let trimmed = raw_line.trim();

        if trimmed.starts_with("```") {
            buffer.apply_tag(&syntax, &line_start, &line_end);
            in_code = !in_code;
        } else if in_code {
            buffer.apply_tag(&code, &line_start, &line_end);
        } else if let Some((level, _)) = parse_heading(trimmed) {
            let tag = match level {
                1 => &h1,
                2 => &h2,
                _ => &h3,
            };
            buffer.apply_tag(tag, &line_start, &line_end);
        } else if trimmed.starts_with('>') {
            buffer.apply_tag(&quote, &line_start, &line_end);
        } else if parse_image_line(trimmed).is_some() {
            buffer.apply_tag(&image, &line_start, &line_end);
        } else {
            // Inline **bold** and `code` spans on normal lines
            apply_delimited(buffer, raw_line, char_offset, "**", &bold);
            apply_delimited(buffer, raw_line, char_offset, "`", &code);
        }

        char_offset += line_chars + 1;
    }
}

fn apply_delimited(
    buffer: &gtk::TextBuffer,
    line: &str,
    line_char_offset: i32,
    delim: &str,
    tag: &gtk::TextTag,
) {
    let mut search_byte = 0usize;
    let delim_len = delim.len();
    while let Some(open_rel) = line[search_byte..].find(delim) {
        let open = search_byte + open_rel;
        let after_open = open + delim_len;
        if let Some(close_rel) = line[after_open..].find(delim) {
            let close = after_open + close_rel + delim_len;
            let start_chars = line[..open].chars().count() as i32;
            let end_chars = line[..close].chars().count() as i32;
            let s = buffer.iter_at_offset(line_char_offset + start_chars);
            let e = buffer.iter_at_offset(line_char_offset + end_chars);
            buffer.apply_tag(tag, &s, &e);
            search_byte = close;
        } else {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_headings_lists_checklists_code_quotes_and_images() {
        let md = "# Title\n\nSome **bold** text.\n\n> Wise words\n\n- [ ] First task\n- [x] Done task\n- Bullet item\n1. Ordered one\n\n```rust\nlet x = 1;\n```\n\n![diagram](assets/abc123.png)\n---";
        let blocks = parse_blocks(md);
        assert_eq!(
            blocks,
            vec![
                Block::Heading {
                    level: 1,
                    text: "Title".into()
                },
                Block::Paragraph("Some **bold** text.".into()),
                Block::Quote("Wise words".into()),
                Block::Checklist {
                    line: 6,
                    checked: false,
                    text: "First task".into()
                },
                Block::Checklist {
                    line: 7,
                    checked: true,
                    text: "Done task".into()
                },
                Block::Bullet {
                    text: "Bullet item".into(),
                    ordered: None
                },
                Block::Bullet {
                    text: "Ordered one".into(),
                    ordered: Some(1)
                },
                Block::CodeBlock {
                    lang: "rust".into(),
                    code: "let x = 1;".into()
                },
                Block::Image {
                    alt: "diagram".into(),
                    src: "assets/abc123.png".into()
                },
                Block::Rule,
            ]
        );
    }

    #[test]
    fn inline_pango_escapes_xml_and_formats_spans() {
        let pango = inline_to_pango("Use **bold**, *italic*, `a < b`, [[My Note]] & #saturn");
        assert!(pango.contains("<b>bold</b>"));
        assert!(pango.contains("<i>italic</i>"));
        assert!(pango.contains("a &lt; b"));
        assert!(pango.contains("&amp;"));
        assert!(pango.contains("My Note"));
        assert!(pango.contains("#saturn"));
    }

    #[test]
    fn toggling_checklist_flips_exact_line() {
        let src = "- [ ] Buy milk\n- [x] Ship code\n";
        let toggled = toggle_checklist_line(src, 0);
        assert_eq!(toggled, "- [x] Buy milk\n- [x] Ship code\n");
        let back = toggle_checklist_line(&toggled, 1);
        assert_eq!(back, "- [x] Buy milk\n- [ ] Ship code\n");
    }

    #[test]
    fn snippet_and_images_extract_cleanly() {
        let md = "# Roadmap\n![shot](assets/deadbeef.png)\n- [ ] Ship **Notes** studio";
        assert_eq!(
            extract_images(md),
            vec![("shot".into(), "assets/deadbeef.png".into())]
        );
        let snippet = plain_snippet(md, 60);
        assert!(snippet.contains("Roadmap"));
        assert!(snippet.contains("Ship Notes studio"));
        assert!(!snippet.contains("deadbeef"));
    }
}
