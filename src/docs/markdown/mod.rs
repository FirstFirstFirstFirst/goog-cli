mod block;
mod inline;
mod render;
mod syntax;
mod warning;

pub use render::{render_markdown, MarkdownExport};
pub use syntax::{
    code_block, code_span, escape_table_cell, escape_text, heading_level, heading_named_style,
    is_code_font, is_ordered_glyph_type, link_destination, protect_line_start, tab_marker,
    BULLET_MARKER, CODE_FONT_FAMILY, HARD_BREAK, HEADING_NAMED_STYLES, SOFT_LINE_BREAK,
    SUBTITLE_NAMED_STYLE, TABLE_CELL_BREAK, TAB_MARKER_CLOSE, TAB_MARKER_OPEN, TITLE_NAMED_STYLE,
};
pub use warning::{MarkdownWarning, MarkdownWarnings};
