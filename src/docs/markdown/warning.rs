use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkdownWarning {
    TitleStyle,
    SubtitleStyle,
    Underline,
    Superscript,
    Subscript,
    InternalLink,
    PendingSuggestion,
    Break,
    Equation,
    TableOfContents,
    UnsupportedObject,
    MergedTableCell,
    TableCellBlock,
    ImageUrlLifetime,
    HorizontalRule,
    BlockQuote,
    RawHtml,
    ImageAltText,
    ListStartNumber,
    MixedListKinds,
    NestedBlock,
}

impl MarkdownWarning {
    pub fn message(self) -> &'static str {
        match self {
            Self::TitleStyle => "Title-styled paragraphs were exported as level 1 headings",
            Self::SubtitleStyle => "Subtitle-styled paragraphs were exported as plain paragraphs",
            Self::Underline => "underline has no Markdown form and was dropped",
            Self::Superscript => "superscript has no Markdown form and was dropped",
            Self::Subscript => "subscript has no Markdown form and was dropped",
            Self::InternalLink => {
                "links to headings, bookmarks or tabs were exported as plain text"
            }
            Self::PendingSuggestion => {
                "pending suggested insertions and deletions were both exported as ordinary text"
            }
            Self::Break => "page and column breaks have no Markdown form and were dropped",
            Self::Equation => "equations have no Markdown form and were dropped",
            Self::TableOfContents => "tables of contents were dropped",
            Self::UnsupportedObject => {
                "embedded objects without an image (such as drawings) were dropped"
            }
            Self::MergedTableCell => {
                "merged table cells have no Markdown form and were exported unmerged"
            }
            Self::TableCellBlock => {
                "lists, headings and nested tables inside table cells were flattened to text"
            }
            Self::ImageUrlLifetime => {
                "image links point to Google-hosted URLs that expire about 30 minutes after export"
            }
            Self::HorizontalRule => {
                "horizontal rules cannot be inserted through the Google Docs API and were dropped"
            }
            Self::BlockQuote => "block quotes have no Google Docs form and were written as plain paragraphs",
            Self::RawHtml => "raw HTML was written as plain text",
            Self::ImageAltText => {
                "image alt text cannot be set through the Google Docs API and was dropped"
            }
            Self::ListStartNumber => {
                "numbered lists written through the Google Docs API start at 1; other start numbers were dropped"
            }
            Self::MixedListKinds => {
                "nested list items take the bullet or number style of their top-level list"
            }
            Self::NestedBlock => {
                "headings, code blocks and lists inside list items or footnotes were written as plain lines"
            }
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkdownWarnings(BTreeMap<MarkdownWarning, usize>);

impl MarkdownWarnings {
    pub(super) fn add(&mut self, warning: MarkdownWarning) {
        *self.0.entry(warning).or_default() += 1;
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn count(&self, warning: MarkdownWarning) -> usize {
        self.0.get(&warning).copied().unwrap_or_default()
    }

    pub fn iter(&self) -> impl Iterator<Item = (MarkdownWarning, usize)> + '_ {
        self.0.iter().map(|(warning, count)| (*warning, *count))
    }
}
