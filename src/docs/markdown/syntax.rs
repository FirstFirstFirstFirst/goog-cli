pub const CODE_FONT_FAMILY: &str = "Courier New";
pub const HEADING_NAMED_STYLES: [&str; 6] = [
    "HEADING_1",
    "HEADING_2",
    "HEADING_3",
    "HEADING_4",
    "HEADING_5",
    "HEADING_6",
];
pub const TITLE_NAMED_STYLE: &str = "TITLE";
pub const SUBTITLE_NAMED_STYLE: &str = "SUBTITLE";
pub const BULLET_MARKER: &str = "-";
pub const TAB_MARKER_OPEN: &str = "<!-- goog:tab ";
pub const TAB_MARKER_CLOSE: &str = " -->";
pub const HARD_BREAK: &str = "\\\n";
pub const TABLE_CELL_BREAK: &str = "<br>";
pub const SOFT_LINE_BREAK: char = '\u{b}';
pub const BULLET_LIST_PRESET: &str = "BULLET_DISC_CIRCLE_SQUARE";
pub const NUMBERED_LIST_PRESET: &str = "NUMBERED_DECIMAL_ALPHA_ROMAN";

const NAMED_MONOSPACE_FONT_FAMILIES: &[&str] = &[
    "courier",
    "courier new",
    "courier prime",
    "consolas",
    "cousine",
    "inconsolata",
    "lucida console",
    "menlo",
    "monaco",
    "anonymous pro",
    "nanum gothic coding",
];
const UNORDERED_GLYPH_TYPES: &[&str] = &["", "NONE", "GLYPH_TYPE_UNSPECIFIED"];

pub fn is_code_font(font_family: &str) -> bool {
    let family = font_family.trim().to_lowercase();
    family.contains("mono")
        || family.ends_with(" code")
        || family.contains(" code ")
        || NAMED_MONOSPACE_FONT_FAMILIES.contains(&family.as_str())
}

pub fn heading_level(named_style_type: &str) -> Option<usize> {
    HEADING_NAMED_STYLES
        .iter()
        .position(|style| *style == named_style_type)
        .map(|position| position + 1)
}

pub fn heading_named_style(level: usize) -> Option<&'static str> {
    HEADING_NAMED_STYLES.get(level.checked_sub(1)?).copied()
}

pub fn is_ordered_glyph_type(glyph_type: &str) -> bool {
    !UNORDERED_GLYPH_TYPES.contains(&glyph_type)
}

pub fn tab_marker(path: &[String]) -> String {
    let encoded = serde_json::to_string(path)
        .unwrap_or_default()
        .replace('>', "\\u003e");
    format!("{TAB_MARKER_OPEN}{encoded}{TAB_MARKER_CLOSE}")
}

pub fn parse_tab_marker(line: &str) -> Option<Vec<String>> {
    let encoded = line
        .trim()
        .strip_prefix(TAB_MARKER_OPEN)?
        .strip_suffix(TAB_MARKER_CLOSE)?;
    serde_json::from_str(encoded).ok()
}

pub fn is_line_break_html(html: &str) -> bool {
    let tag = html.trim().to_ascii_lowercase().replace(' ', "");
    tag == TABLE_CELL_BREAK || tag == "<br/>"
}

pub fn escape_text(text: &str) -> String {
    let chars = text.chars().collect::<Vec<_>>();
    let mut escaped = String::with_capacity(text.len());
    for (position, &character) in chars.iter().enumerate() {
        let needs_escape = match character {
            '\\' | '`' | '*' | '[' | ']' | '<' | '~' => true,
            '_' => {
                let before = position
                    .checked_sub(1)
                    .and_then(|previous| chars.get(previous));
                let after = chars.get(position + 1);
                !(before.is_some_and(|c| c.is_alphanumeric())
                    && after.is_some_and(|c| c.is_alphanumeric()))
            }
            '&' => starts_entity(&chars[position + 1..]),
            _ => false,
        };
        if needs_escape {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

pub fn protect_line_start(line: &str) -> String {
    let Some(first) = line.chars().next() else {
        return String::new();
    };
    if matches!(first, '#' | '-' | '+' | '=' | '>' | '|') {
        return format!("\\{line}");
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && matches!(line[digits..].chars().next(), Some('.' | ')')) {
        return format!("{}\\{}", &line[..digits], &line[digits..]);
    }
    line.to_string()
}

pub fn code_span(code: &str) -> String {
    let fence = "`".repeat(longest_run(code, '`') + 1);
    if code.starts_with('`') || code.ends_with('`') {
        format!("{fence} {code} {fence}")
    } else {
        format!("{fence}{code}{fence}")
    }
}

pub fn code_block(code: &str) -> String {
    let fence = "`".repeat((longest_run(code, '`') + 1).max(3));
    format!("{fence}\n{code}\n{fence}")
}

pub fn link_destination(url: &str) -> String {
    if url.contains(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | '<' | '>')) {
        format!("<{}>", url.replace('<', "%3C").replace('>', "%3E"))
    } else {
        url.to_string()
    }
}

pub fn escape_table_cell(cell: &str) -> String {
    cell.replace('|', "\\|")
}

fn longest_run(text: &str, target: char) -> usize {
    let mut longest = 0;
    let mut current = 0;
    for character in text.chars() {
        if character == target {
            current += 1;
            longest = longest.max(current);
        } else {
            current = 0;
        }
    }
    longest
}

fn starts_entity(rest: &[char]) -> bool {
    let name_length = rest
        .iter()
        .take_while(|c| c.is_ascii_alphanumeric() || **c == '#')
        .count();
    name_length > 0 && rest.get(name_length) == Some(&';')
}
